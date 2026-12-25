//! Ajusta `-N` por host medindo o throughput real, em vez de confiar num
//! numero fixo em Config.
//!
//! O numero em Config e um chute que o usuario tem que dar sem informacao: alto
//! demais toma 429, baixo demais desperdiça banda, e o valor certo depende do
//! host e do momento. O limitador por host e o contador de 429 ja existem — o
//! que faltava era fechar o laco.
//!
//! Ficou possivel agora porque o B23 fez o freio de 429 funcionar de verdade:
//! antes, `-N` e `--concurrent-fragments` disputavam e o valor efetivo nao era
//! o que o codigo pensava, entao nao havia sinal confiavel para realimentar.
//!
//! A decisao e pura: dadas amostras de throughput e o historico de 429, qual
//! deve ser o proximo `-N`. Medir e I/O.
//!
//! Origem: controle de congestionamento de CDN — subir devagar, cair rapido.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Limites do ajuste. Um host nunca sai desta faixa, por mais que as medicoes
/// sugiram: o teto protege o servidor e o piso garante que o download anda.
pub const MIN_N: u32 = 1;
pub const MAX_N: u32 = 16;

/// Orçamento de conexões da máquina inteira, somando todos os downloads
/// ativos. O stress de 2/4/8 downloads de 1 GiB no loopback (estudo 66)
/// saturou acima de 32 conexões: 4 downloads × 8 segmentos rendeu 3,9 GB/s e
/// 8 × 8 caiu para 1,9 GB/s. Vinte e quatro deixa 3 downloads com o `-N 8`
/// cheio e reparte o resto quando a fila enche.
pub const GLOBAL_CONNECTION_BUDGET: u32 = 24;

static ACTIVE_DOWNLOADS: AtomicU32 = AtomicU32::new(0);

/// Quantos downloads estão puxando bytes agora (yt-dlp ou fetcher direto).
pub fn active_downloads() -> u32 {
    ACTIVE_DOWNLOADS.load(Ordering::Relaxed)
}

/// Marca um download como ativo enquanto o guard vive.
pub struct ActiveDownloadGuard(());

impl ActiveDownloadGuard {
    pub fn new() -> Self {
        ACTIVE_DOWNLOADS.fetch_add(1, Ordering::Relaxed);
        Self(())
    }
}

impl Default for ActiveDownloadGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ActiveDownloadGuard {
    fn drop(&mut self) {
        ACTIVE_DOWNLOADS.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Teto por download dado o orçamento global e quantos downloads o dividem.
///
/// `active` inclui o download que está perguntando. Nunca abaixo de `MIN_N`:
/// um download sempre anda, mesmo que a fila esteja lotada.
pub fn per_download_ceiling(budget: u32, active: u32) -> u32 {
    (budget / active.max(1)).clamp(MIN_N, MAX_N)
}

/// Ganho minimo para justificar subir mais.
///
/// Dez por cento: abaixo disso a diferenca se confunde com variacao normal de
/// rede, e subir `-N` atras de ruido so aumenta a chance de 429.
pub const MEANINGFUL_GAIN: f64 = 1.10;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Sample {
    pub concurrency: u32,
    /// Bytes por segundo observados com essa concorrencia.
    pub throughput_bps: f64,
}

/// Cap on remembered samples per host: old measurements stop describing the
/// host, and an unbounded history would grow for the life of the process.
pub const MAX_SAMPLES_PER_HOST: usize = 32;

/// Clean (valid, non-rate-limited) samples needed to decay one remembered
/// 429/503 hit. Recovery is gradual: one hit per `CLEAN_SUCCESSES_TO_DECAY`.
pub const CLEAN_SUCCESSES_TO_DECAY: u32 = 3;

#[derive(Debug, Clone, Default, Serialize)]
pub struct HostStats {
    samples: Vec<Sample>,
    rate_limit_hits: u32,
    clean_successes: u32,
}

impl HostStats {
    /// Records one clean sample. Returns `true` when the sample decayed a
    /// remembered rate-limit hit (so callers can persist the new limit).
    pub fn record(&mut self, concurrency: u32, throughput_bps: f64) -> bool {
        if throughput_bps.is_finite() && throughput_bps > 0.0 {
            if self.samples.len() >= MAX_SAMPLES_PER_HOST {
                self.samples.remove(0);
            }
            self.samples.push(Sample {
                concurrency,
                throughput_bps,
            });
            if self.rate_limit_hits > 0 {
                self.clean_successes = self.clean_successes.saturating_add(1);
                if self.clean_successes >= CLEAN_SUCCESSES_TO_DECAY {
                    self.rate_limit_hits = self.rate_limit_hits.saturating_sub(1);
                    self.clean_successes = 0;
                    return true;
                }
            }
        }
        false
    }

    pub fn record_rate_limit(&mut self) {
        self.rate_limit_hits = self.rate_limit_hits.saturating_add(1);
        self.clean_successes = 0;
    }

    /// Melhor throughput observado para uma dada concorrencia.
    ///
    /// Melhor e nao media: uma amostra ruim costuma ser interferencia local
    /// (outro download, wifi), nao a capacidade real daquele nivel.
    fn best_at(&self, concurrency: u32) -> Option<f64> {
        self.samples
            .iter()
            .filter(|s| s.concurrency == concurrency)
            .map(|s| s.throughput_bps)
            .fold(None, |acc: Option<f64>, v| {
                Some(acc.map_or(v, |a| a.max(v)))
            })
    }
}

/// Proximo `-N` para o host.
///
/// Sobe devagar e cai rapido, que e a assimetria certa: subir errado custa um
/// 429 e um retry; descer errado custa um pouco de velocidade.
pub fn next_concurrency(stats: &HostStats, current: u32) -> u32 {
    let current = current.clamp(MIN_N, MAX_N);

    // 429 domina qualquer medicao de velocidade. Nao adianta o throughput
    // parecer bom se o host esta recusando.
    if stats.rate_limit_hits > 0 {
        let penalizado = current / 2u32.pow(stats.rate_limit_hits.min(3));
        return penalizado.clamp(MIN_N, MAX_N);
    }

    let Some(atual) = stats.best_at(current) else {
        return current; // sem medicao ainda: nao mexe
    };

    match stats.best_at(current.saturating_sub(1)) {
        // Se um nivel abaixo era melhor, subir foi erro — desce.
        Some(anterior) if anterior > atual * MEANINGFUL_GAIN => (current - 1).clamp(MIN_N, MAX_N),
        _ => {
            // Só sobe se o degrau anterior mostrou ganho real.
            let vale_subir = match stats.best_at(current.saturating_sub(1)) {
                Some(anterior) => atual > anterior * MEANINGFUL_GAIN,
                None => true, // primeiro degrau medido: tenta subir uma vez
            };
            if vale_subir {
                (current + 1).clamp(MIN_N, MAX_N)
            } else {
                current
            }
        }
    }
}

/// How long a learned host limit is remembered across restarts (24 h).
pub const RATE_LIMIT_MEMORY_SECS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct RememberedLimit {
    pub rate_limit_hits: u32,
    pub last_at: u64,
}

/// Loads remembered limits, keeping only fresh entries. The TTL check guards
/// clock skew explicitly: an entry timestamped in the future (`last_at > now`)
/// is rejected, never treated as age zero.
pub fn load_remembered(path: &Path, now: u64) -> HashMap<String, RememberedLimit> {
    let Ok(bytes) = std::fs::read(path) else {
        return HashMap::new();
    };
    let map: HashMap<String, RememberedLimit> = serde_json::from_slice(&bytes).unwrap_or_default();
    map.into_iter()
        .filter(|(_, r)| now >= r.last_at && now - r.last_at <= RATE_LIMIT_MEMORY_SECS)
        .collect()
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn unique_tmp(path: &Path) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".tmp.{}-{}", std::process::id(), n));
    PathBuf::from(tmp)
}

/// Serializes snapshot writes so concurrent persist threads cannot interleave
/// their load-modify-write cycles. This lock guards only file IO; it is never
/// the tuner lock and is only taken on the spawned persist thread.
static PERSIST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Writes one host's remembered limit to disk (atomic tmp + rename). Called
/// from a spawned thread, strictly outside the tuner mutex: `record` /
/// `record_rate_limit` hand it a snapshot and return immediately.
fn persist_snapshot(path: &Path, host: &str, rate_limit_hits: u32, now: u64) {
    let _guard = PERSIST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut map = load_remembered(path, now);
    if rate_limit_hits == 0 {
        map.remove(host);
    } else {
        let entry = map.entry(host.to_string()).or_default();
        entry.rate_limit_hits = rate_limit_hits;
        entry.last_at = now;
    }
    if let Some(dir) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(dir) {
            tracing::debug!("[adaptive] cannot create host-limits dir: {}", e);
            return;
        }
    }
    let tmp = unique_tmp(path);
    let bytes = match serde_json::to_vec_pretty(&map) {
        Ok(b) => b,
        Err(e) => {
            tracing::debug!("[adaptive] cannot serialize host limits: {}", e);
            return;
        }
    };
    if let Err(e) = std::fs::write(&tmp, bytes) {
        tracing::debug!("[adaptive] cannot write {}: {}", tmp.display(), e);
        let _ = std::fs::remove_file(&tmp);
        return;
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        tracing::debug!("[adaptive] cannot rename {}: {}", tmp.display(), e);
        let _ = std::fs::remove_file(&tmp);
    }
}

/// Estado por host, para o ajuste sobreviver entre downloads.
#[derive(Debug, Default)]
pub struct ConcurrencyTuner {
    hosts: HashMap<String, HostStats>,
    store: Option<PathBuf>,
}

impl ConcurrencyTuner {
    /// Tuner backed by a limits file. The file is read here, before the tuner
    /// is wrapped in any mutex, so loading never happens under a lock.
    pub fn with_store(path: PathBuf) -> Self {
        let mut hosts: HashMap<String, HostStats> = HashMap::new();
        for (host, r) in load_remembered(&path, unix_now()) {
            hosts.entry(host).or_default().rate_limit_hits = r.rate_limit_hits;
        }
        Self {
            hosts,
            store: Some(path),
        }
    }

    /// Schedules a snapshot write on a fresh thread. Synchronous disk IO must
    /// never run while the caller holds the tuner lock (callers lock the global
    /// tuner around `record`), so the write happens on the spawned thread,
    /// which only touches the file and `PERSIST_LOCK`.
    fn schedule_persist(&self, host: &str) {
        let Some(path) = self.store.clone() else {
            return;
        };
        let hits = self.hosts.get(host).map_or(0, |s| s.rate_limit_hits);
        let host = host.to_string();
        let spawned = std::thread::Builder::new()
            .name("host-limits-persist".to_string())
            .spawn(move || persist_snapshot(&path, &host, hits, unix_now()));
        if let Err(e) = spawned {
            tracing::debug!("[adaptive] cannot spawn persist thread: {}", e);
        }
    }

    pub fn record(&mut self, host: &str, concurrency: u32, throughput_bps: f64) {
        let decayed = self
            .hosts
            .entry(host.to_string())
            .or_default()
            .record(concurrency, throughput_bps);
        if decayed {
            self.schedule_persist(host);
        }
    }

    pub fn record_rate_limit(&mut self, host: &str) {
        self.hosts
            .entry(host.to_string())
            .or_default()
            .record_rate_limit();
        self.schedule_persist(host);
    }

    /// `ceiling` e o numero de Config: vira **teto**, nao valor fixo. O teto
    /// ainda e cortado pelo orcamento global de conexoes repartido entre os
    /// downloads ativos (`GLOBAL_CONNECTION_BUDGET`).
    pub fn suggest(&self, host: &str, current: u32, ceiling: u32) -> u32 {
        let shared = per_download_ceiling(GLOBAL_CONNECTION_BUDGET, active_downloads());
        self.suggest_with_ceiling(host, current, ceiling.min(shared))
    }

    /// `suggest` sem o orcamento global: a regra por host, pura.
    pub fn suggest_with_ceiling(&self, host: &str, current: u32, ceiling: u32) -> u32 {
        let teto = ceiling.clamp(MIN_N, MAX_N);
        match self.hosts.get(host) {
            Some(stats) => next_concurrency(stats, current).min(teto),
            None => current.min(teto),
        }
    }
}

/// Um tuner por processo, compartilhado entre o downloader direto e o yt-dlp.
///
/// O host é o mesmo nos dois caminhos (um 429 do `googlevideo.com` vale para
/// qualquer um deles), então dividir as estatísticas é o comportamento certo.
/// `tokio::sync::Mutex` porque é travado dentro de código async.
pub fn global() -> &'static tokio::sync::Mutex<ConcurrencyTuner> {
    static TUNER: std::sync::OnceLock<tokio::sync::Mutex<ConcurrencyTuner>> =
        std::sync::OnceLock::new();
    TUNER.get_or_init(|| {
        // Loading (sync disk IO) happens inside `with_store`, before the
        // tuner is wrapped in its mutex: never under the lock.
        let store = if cfg!(test) {
            None
        } else {
            crate::core::paths::app_data_dir().map(|d| d.join("tools").join("host-limits.json"))
        };
        tokio::sync::Mutex::new(
            store.map_or_else(ConcurrencyTuner::default, ConcurrencyTuner::with_store),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: f64 = 1_000_000.0;

    #[test]
    fn orcamento_global_reparte_entre_downloads_ativos() {
        assert_eq!(per_download_ceiling(24, 0), 16); // MAX_N
        assert_eq!(per_download_ceiling(24, 1), 16);
        assert_eq!(per_download_ceiling(24, 3), 8);
        assert_eq!(per_download_ceiling(24, 6), 4);
        assert_eq!(per_download_ceiling(24, 100), 1); // nunca abaixo de MIN_N
    }

    #[test]
    fn guard_conta_e_desconta() {
        let antes = active_downloads();
        {
            let _a = ActiveDownloadGuard::new();
            let _b = ActiveDownloadGuard::new();
            assert_eq!(active_downloads(), antes + 2);
        }
        assert_eq!(active_downloads(), antes);
    }

    #[test]
    fn sem_medicao_nenhuma_nao_mexe() {
        // Ajustar sem dado seria adivinhar, que e o que a feature veio evitar.
        let s = HostStats::default();
        assert_eq!(next_concurrency(&s, 4), 4);
    }

    #[test]
    fn sobe_quando_o_degrau_anterior_mostrou_ganho_real() {
        let mut s = HostStats::default();
        s.record(3, 3.0 * MB);
        s.record(4, 5.0 * MB); // +66%, bem acima do ruido
        assert_eq!(next_concurrency(&s, 4), 5);
    }

    #[test]
    fn nao_sobe_atras_de_ruido() {
        // 5% de diferenca se confunde com variacao normal de rede; subir por
        // isso so aumenta a chance de 429 sem ganhar velocidade.
        let mut s = HostStats::default();
        s.record(3, 5.0 * MB);
        s.record(4, 5.25 * MB);
        assert_eq!(next_concurrency(&s, 4), 4);
    }

    #[test]
    fn desce_quando_subir_piorou() {
        let mut s = HostStats::default();
        s.record(3, 8.0 * MB);
        s.record(4, 5.0 * MB); // subir custou velocidade
        assert_eq!(next_concurrency(&s, 4), 3);
    }

    #[test]
    fn rate_limit_derruba_rapido_e_ignora_o_throughput() {
        // Assimetria deliberada: subir errado custa 429 e retry, descer errado
        // custa um pouco de velocidade. E throughput bom nao significa nada se
        // o host esta recusando.
        let mut s = HostStats::default();
        s.record(8, 50.0 * MB);
        s.record_rate_limit();
        assert_eq!(next_concurrency(&s, 8), 4);

        s.record_rate_limit();
        assert_eq!(next_concurrency(&s, 8), 2);

        s.record_rate_limit();
        assert_eq!(next_concurrency(&s, 8), 1);
    }

    #[test]
    fn nunca_sai_da_faixa() {
        let mut s = HostStats::default();
        s.record(16, 100.0 * MB);
        s.record(15, 10.0 * MB);
        assert_eq!(next_concurrency(&s, 16), MAX_N, "nao passa do teto");

        let mut baixo = HostStats::default();
        for _ in 0..10 {
            baixo.record_rate_limit();
        }
        assert_eq!(next_concurrency(&baixo, 1), MIN_N, "nao vai abaixo de 1");
    }

    #[test]
    fn amostra_ruim_nao_apaga_a_boa() {
        // Interferencia local (outro download, wifi) nao e a capacidade real do
        // nivel. Por isso o melhor, e nao a media.
        let mut s = HostStats::default();
        s.record(3, 3.0 * MB);
        s.record(4, 5.0 * MB);
        s.record(4, 0.1 * MB); // pico de interferencia
        assert_eq!(next_concurrency(&s, 4), 5, "a amostra ruim nao deve mandar");
    }

    #[test]
    fn medicao_invalida_e_descartada() {
        let mut s = HostStats::default();
        s.record(4, f64::NAN);
        s.record(4, -1.0);
        s.record(4, 0.0);
        assert_eq!(next_concurrency(&s, 4), 4, "sem amostra valida, nao mexe");
    }

    #[test]
    fn o_numero_de_config_vira_teto_e_nao_valor_fixo() {
        // O ponto da feature: o usuario deixa de adivinhar um numero e passa a
        // declarar um limite.
        let mut t = ConcurrencyTuner::default();
        t.record("youtube.com", 3, 3.0 * MB);
        t.record("youtube.com", 4, 6.0 * MB);
        assert_eq!(t.suggest("youtube.com", 4, 16), 5, "abaixo do teto, sobe");
        assert_eq!(t.suggest("youtube.com", 4, 4), 4, "o teto segura");
    }

    #[test]
    fn hosts_nao_contaminam_uns_aos_outros() {
        // 429 do YouTube nao pode reduzir a concorrencia do Bilibili.
        let mut t = ConcurrencyTuner::default();
        t.record_rate_limit("youtube.com");
        assert_eq!(t.suggest("youtube.com", 8, 16), 4);
        assert_eq!(t.suggest("bilibili.com", 8, 16), 8);
    }

    #[test]
    fn sample_history_is_capped_at_32_and_drops_the_oldest() {
        let mut s = HostStats::default();
        for i in 0..(MAX_SAMPLES_PER_HOST as u32 + 8) {
            s.record(i, (i as f64 + 1.0) * MB);
        }
        assert_eq!(s.samples.len(), MAX_SAMPLES_PER_HOST);
        assert_eq!(
            s.samples.first().map(|x| x.concurrency),
            Some(8),
            "the 8 oldest samples were evicted FIFO"
        );
        assert_eq!(s.samples.last().map(|x| x.concurrency), Some(39));
    }

    #[test]
    fn clean_samples_gradually_decay_rate_limit_hits() {
        let mut s = HostStats::default();
        s.record(7, 5.0 * MB);
        s.record(8, 10.0 * MB);
        s.record_rate_limit();
        s.record_rate_limit();
        assert_eq!(next_concurrency(&s, 8), 2, "two hits halve twice");

        // Two clean samples are not enough; the third decays one hit.
        assert!(!s.record(8, 10.0 * MB));
        assert!(!s.record(8, 10.0 * MB));
        assert_eq!(s.rate_limit_hits, 2);
        assert!(s.record(8, 10.0 * MB), "third clean sample decays");
        assert_eq!(next_concurrency(&s, 8), 4, "one hit left");

        assert!(!s.record(8, 10.0 * MB));
        assert!(!s.record(8, 10.0 * MB));
        assert!(s.record(8, 10.0 * MB));
        assert_eq!(s.rate_limit_hits, 0);
        assert_eq!(
            next_concurrency(&s, 8),
            9,
            "fully decayed: throughput rule applies again"
        );
    }

    #[test]
    fn rate_limit_resets_the_clean_sample_streak() {
        let mut s = HostStats::default();
        s.record_rate_limit();
        s.record(8, 10.0 * MB);
        s.record(8, 10.0 * MB);
        s.record_rate_limit();
        assert_eq!(s.rate_limit_hits, 2);
        assert_eq!(s.clean_successes, 0, "a new hit restarts the decay streak");
    }

    fn temp_limits_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "libreget-adaptive-test-{}-{}",
            std::process::id(),
            name
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("host-limits.json")
    }

    #[test]
    fn remembered_limits_expire_after_24h_and_future_timestamps_are_rejected() {
        let path = temp_limits_file("ttl.json");
        let now = 1_800_000_000u64;
        let mut map = HashMap::new();
        map.insert(
            "fresh.test".to_string(),
            RememberedLimit {
                rate_limit_hits: 1,
                last_at: now - 100,
            },
        );
        map.insert(
            "edge.test".to_string(),
            RememberedLimit {
                rate_limit_hits: 2,
                last_at: now - RATE_LIMIT_MEMORY_SECS,
            },
        );
        map.insert(
            "expired.test".to_string(),
            RememberedLimit {
                rate_limit_hits: 3,
                last_at: now - RATE_LIMIT_MEMORY_SECS - 1,
            },
        );
        map.insert(
            "future.test".to_string(),
            RememberedLimit {
                rate_limit_hits: 4,
                last_at: now + 100,
            },
        );
        std::fs::write(&path, serde_json::to_vec_pretty(&map).unwrap()).unwrap();

        let loaded = load_remembered(&path, now);
        assert_eq!(loaded.get("fresh.test").map(|r| r.rate_limit_hits), Some(1));
        assert_eq!(
            loaded.get("edge.test").map(|r| r.rate_limit_hits),
            Some(2),
            "exactly at the TTL boundary is still fresh"
        );
        assert!(
            !loaded.contains_key("expired.test"),
            "older than 24h is dropped"
        );
        assert!(
            !loaded.contains_key("future.test"),
            "last_at in the future (clock skew) must be rejected, not treated as age zero"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn persist_snapshot_round_trips_and_removes_at_zero_hits() {
        let dir =
            std::env::temp_dir().join(format!("libreget-adaptive-persist-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("host-limits.json");
        let now = 1_800_000_000u64;

        persist_snapshot(&path, "cdn.test", 2, now);
        let loaded = load_remembered(&path, now);
        assert_eq!(loaded.get("cdn.test").map(|r| r.rate_limit_hits), Some(2));
        assert_eq!(loaded.get("cdn.test").map(|r| r.last_at), Some(now));

        persist_snapshot(&path, "cdn.test", 0, now);
        assert!(
            !load_remembered(&path, now).contains_key("cdn.test"),
            "zero hits removes the remembered entry"
        );

        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path() != path)
            .collect();
        assert!(
            leftovers.is_empty(),
            "atomic write must not leave tmp files behind: {:?}",
            leftovers.iter().map(|e| e.path()).collect::<Vec<_>>()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn with_store_restores_only_fresh_remembered_hits() {
        let path = temp_limits_file("with-store.json");
        let now = unix_now();
        let mut map = HashMap::new();
        map.insert(
            "youtube.com".to_string(),
            RememberedLimit {
                rate_limit_hits: 1,
                last_at: now,
            },
        );
        std::fs::write(&path, serde_json::to_vec_pretty(&map).unwrap()).unwrap();

        let tuner = ConcurrencyTuner::with_store(path.clone());
        assert_eq!(tuner.suggest_with_ceiling("youtube.com", 8, 16), 4);
        assert_eq!(tuner.suggest_with_ceiling("bilibili.com", 8, 16), 8);
        let _ = std::fs::remove_file(&path);
    }
}
