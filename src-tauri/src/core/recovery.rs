use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const RECOVERY_FILE: &str = "recovery.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryItem {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub platform: String,
    pub output_dir: String,
    #[serde(default)]
    pub download_mode: Option<String>,
    #[serde(default)]
    pub quality: Option<String>,
    #[serde(default)]
    pub format_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_selection: Option<crate::models::media::AudioSelection>,
    #[serde(default)]
    pub referer: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RecoveryFile {
    #[serde(default)]
    items: Vec<RecoveryItem>,
}

static STORE: OnceLock<Mutex<HashMap<u64, RecoveryItem>>> = OnceLock::new();

fn store() -> &'static Mutex<HashMap<u64, RecoveryItem>> {
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Lock tolerante a poison: um panic segurando o store nao pode derrubar
/// todo caminho de recovery pelo resto da sessao.
fn lock_store() -> std::sync::MutexGuard<'static, HashMap<u64, RecoveryItem>> {
    store().lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub(crate) fn test_data_dir() -> &'static PathBuf {
    // Testes que tocam o store apontam o app-data para um diretorio unico em
    // /tmp: sem isto, `persist`/`discard_pending` escreveriam (ou apagariam!)
    // o WAL real de quem roda a suite no dev.
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir =
            std::env::temp_dir().join(format!("libreget-recovery-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::env::set_var("LIBREGET_DATA_DIR", &dir);
        dir
    })
}

fn file_path() -> Option<PathBuf> {
    crate::core::paths::app_data_dir().map(|d| d.join(RECOVERY_FILE))
}

const WAL_FILE: &str = "queue.wal";

fn wal_path() -> Option<PathBuf> {
    crate::core::paths::app_data_dir().map(|d| d.join(WAL_FILE))
}

/// Anexa um registro ao log, com `fsync` por registro.
///
/// Isto e o ponto do B32: o formato anterior reescrevia o arquivo inteiro a
/// cada mudanca, entao um crash no meio da escrita podia levar a fila toda.
/// Anexar so pode corromper o ultimo registro, e o `decode_log` descarta a
/// linha truncada e mantem o resto.
fn append(record: &crate::core::queue_wal::WalRecord) {
    let Some(path) = wal_path() else { return };
    let Some(parent) = path.parent() else { return };
    if let Err(e) = std::fs::create_dir_all(parent) {
        tracing::warn!("[recovery] create_dir_all failed: {}", e);
        return;
    }
    let Some(line) = crate::core::queue_wal::encode(record) else {
        tracing::warn!("[recovery] encode failed");
        return;
    };
    let result = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        f.write_all(line.as_bytes())?;
        f.write_all(b"\n")?;
        // Sem o fsync, o WAL nao vale mais que o JSON: o kernel pode nao ter
        // escrito nada quando o processo morre.
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = result {
        tracing::warn!("[recovery] append failed: {}", e);
    }
}

fn enqueued_record(item: &RecoveryItem, position: u32) -> crate::core::queue_wal::WalRecord {
    crate::core::queue_wal::WalRecord::Enqueued {
        id: item.id,
        url: item.url.clone(),
        title: item.title.clone(),
        platform: item.platform.clone(),
        output_dir: item.output_dir.clone(),
        quality: item.quality.clone(),
        download_mode: item.download_mode.clone(),
        format_id: item.format_id.clone(),
        audio_selection: item.audio_selection.clone().map(Box::new),
        referer: item.referer.clone(),
        position,
    }
}

fn recovered_to_item(r: &crate::core::queue_wal::RecoveredItem) -> RecoveryItem {
    RecoveryItem {
        id: r.id,
        url: r.url.clone(),
        title: r.title.clone(),
        platform: r.platform.clone(),
        output_dir: r.output_dir.clone(),
        download_mode: r.download_mode.clone(),
        quality: r.quality.clone(),
        format_id: r.format_id.clone(),
        audio_selection: r.audio_selection.clone(),
        referer: r.referer.clone(),
    }
}

/// Converte um `recovery.json` da 0.7.x para o WAL, uma vez so.
///
/// Retorna os itens migrados. O JSON e renomeado em vez de apagado: se algo
/// der errado na primeira execucao com o WAL, o arquivo original ainda esta la.
/// Ordem em que os itens do `recovery.json` entram no WAL.
///
/// Estavel por id: o JSON nao guardava posicao, e inventar uma ordem arbitraria
/// mudaria a fila do usuario sem motivo. Separado do I/O para poder ser testado
/// sem tocar em disco nem no estado global.
fn ordenar_para_migracao(mut itens: Vec<RecoveryItem>) -> Vec<RecoveryItem> {
    itens.sort_by_key(|i| i.id);
    itens
}

/// Le um `recovery.json` da 0.7.x e devolve os registros equivalentes.
///
/// Puro de proposito: e a funcao que o teste de migracao precisa exercitar, e
/// e onde um campo esquecido some em silencio.
fn json_para_registros(content: &str) -> Vec<crate::core::queue_wal::WalRecord> {
    let parsed: RecoveryFile = match serde_json::from_str(content) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    ordenar_para_migracao(parsed.items)
        .iter()
        .enumerate()
        .map(|(pos, item)| enqueued_record(item, pos as u32))
        .collect()
}

fn migrate_from_json() -> Vec<RecoveryItem> {
    let Some(json_path) = file_path() else {
        return Vec::new();
    };
    let Ok(content) = std::fs::read_to_string(&json_path) else {
        return Vec::new();
    };

    // Mesma funcao que o teste de migracao exercita. Se a producao parseasse
    // por fora, o teste estaria provando algo que ninguem executa.
    let registros = json_para_registros(&content);
    if registros.is_empty() && !content.trim().is_empty() {
        tracing::warn!("[recovery] recovery.json ilegivel ou vazio, nada migrado");
    }
    for r in &registros {
        append(r);
    }
    let itens: Vec<RecoveryItem> = crate::core::queue_wal::replay(&registros)
        .iter()
        .map(recovered_to_item)
        .collect();

    let destino = json_path.with_extension("json.migrated");
    if let Err(e) = std::fs::rename(&json_path, &destino) {
        tracing::warn!("[recovery] nao foi possivel renomear o json migrado: {}", e);
    }
    tracing::info!("[recovery] {} itens migrados do recovery.json", itens.len());
    itens
}

pub fn init_from_disk() {
    let mut guard = lock_store();
    guard.clear();

    let wal = wal_path().and_then(|p| std::fs::read_to_string(p).ok());
    match wal {
        Some(contents) => {
            let (records, descartados) = crate::core::queue_wal::decode_log(&contents);
            if descartados > 0 {
                // Esperado apos um crash: a ultima linha estava pela metade.
                tracing::warn!(
                    "[recovery] {} registro(s) truncado(s) descartado(s)",
                    descartados
                );
            }
            // Compactacao na abertura: a linha truncada precisa sair do
            // arquivo antes do proximo append colar nela, e registro de item
            // terminado nao precisa ser relido para sempre. A reescrita e
            // atomica (queue_wal::rewrite_compacted), entao um crash no meio
            // dela mantem o WAL antigo inteiro.
            if crate::core::queue_wal::should_compact_on_open(&records, descartados) {
                let compacted = crate::core::queue_wal::compact(&records);
                if let Some(path) = wal_path() {
                    if let Err(e) = crate::core::queue_wal::rewrite_compacted(&path, &compacted) {
                        tracing::warn!("[recovery] compactacao do WAL falhou: {}", e);
                    }
                }
            }
            for r in crate::core::queue_wal::replay(&records) {
                guard.insert(r.id, recovered_to_item(&r));
            }
        }
        None => {
            drop(guard);
            let migrados = migrate_from_json();
            let mut guard = lock_store();
            for item in migrados {
                guard.insert(item.id, item);
            }
        }
    }
}

pub fn persist(item: RecoveryItem) {
    // O store e atualizado sob lock; o append (com fsync) acontece depois,
    // fora do lock — fsync segurando mutex serializa a fila inteira atras
    // do disco. A ordem entre appends concorrentes nao importa: o replay
    // ordena por `position`, que e calculado aqui dentro.
    let record = {
        let mut guard = lock_store();
        let position = guard.len() as u32;
        let record = enqueued_record(&item, position);
        guard.insert(item.id, item);
        record
    };
    append(&record);
}

pub fn remove(id: u64) {
    remove_pending_item(id);
}

/// Remove um item pendente de recuperacao. Devolve se ele existia.
///
/// E o que o restore usa por item: so sai da fila de recuperacao quem foi
/// restaurado de verdade. Limpar tudo antes do loop (o comportamento antigo)
/// fazia um item que falhou no restore sumir em silencio — e o proximo boot
/// nao o oferecia de novo.
pub fn remove_pending_item(id: u64) -> bool {
    let removed = lock_store().remove(&id).is_some();
    if removed {
        append(&crate::core::queue_wal::WalRecord::Removed { id });
    }
    removed
}

/// Descarta todos os pendentes: esvazia o store e apaga o WAL (e o
/// `recovery.json` legado, senao o proximo boot o migraria de volta).
/// O unlink e atomico por construcao; nada depende de reescrever o arquivo.
pub fn discard_pending() {
    lock_store().clear();
    if let Some(path) = wal_path() {
        let _ = std::fs::remove_file(path);
    }
    if let Some(path) = file_path() {
        let _ = std::fs::remove_file(path);
    }
}

/// Item comecou a baixar: gravado pelo scheduler assim que o slot e ocupado,
/// para a recuperacao saber que ele estava rodando (e com que progresso).
pub fn record_started(id: u64) {
    append(&crate::core::queue_wal::WalRecord::Started { id });
}

/// Progresso, ja throttled pelo chamador (`queue_wal::should_log_progress`:
/// so a cada 5%). Append com fsync por evento sem throttle transformaria o
/// WAL em gargalo de I/O num download rapido.
pub fn record_progress(id: u64, percent: f64, downloaded_bytes: Option<u64>) {
    append(&crate::core::queue_wal::WalRecord::Progress {
        id,
        percent,
        downloaded_bytes,
    });
}

pub fn list() -> Vec<RecoveryItem> {
    let guard = lock_store();
    guard.values().cloned().collect()
}

pub fn clear_all() {
    discard_pending();
}

#[cfg(test)]
mod migracao_tests {
    use super::*;
    use crate::core::queue_wal::{replay, WalRecord};

    /// Recorte no formato exato que a 0.7.x gravava, com `referer` preenchido.
    const JSON_0_7_X: &str = r#"{
      "items": [
        {
          "id": 7,
          "url": "https://exemplo.com/b",
          "title": "Segundo",
          "platform": "youtube",
          "output_dir": "/downloads",
          "download_mode": "audio",
          "quality": "720p",
          "format_id": "140",
          "referer": "https://exemplo.com/pagina"
        },
        {
          "id": 2,
          "url": "https://exemplo.com/a",
          "title": "Primeiro",
          "platform": "instagram",
          "output_dir": "/downloads"
        }
      ]
    }"#;

    #[test]
    fn audio_selection_survives_wal_replay_and_compaction() {
        use crate::core::queue_wal::{compact, decode_log, encode};
        let legacy = replay(&json_para_registros(JSON_0_7_X));
        let mut item = recovered_to_item(&legacy[1]);
        assert!(item.audio_selection.is_none());
        for (mode, video, output) in [("audio", None, Some("mp3")), ("auto", Some("137"), None)] {
            item.download_mode = Some(mode.into());
            item.format_id = video.map(str::to_owned);
            item.audio_selection = Some(crate::models::media::AudioSelection {
                format_id: Some("251-0".into()),
                language: Some("es".into()),
                kind: Some(crate::models::media::AudioTrackKind::Original),
                output: output.map(str::to_owned),
            });
            let record = enqueued_record(&item, 0);
            let (records, dropped) = decode_log(&(encode(&record).unwrap() + "\n"));
            assert_eq!(dropped, 0);
            let restored = recovered_to_item(&replay(&compact(&records))[0]);
            assert_eq!(restored.download_mode, item.download_mode);
            assert_eq!(restored.format_id, item.format_id);
            assert_eq!(restored.audio_selection, item.audio_selection);
        }
    }

    #[test]
    fn migracao_preserva_o_referer() {
        // O `Enqueued` do WAL nao tinha `referer` quando a #217 foi escrita.
        // Sem este teste, migrar teria descartado o campo em silencio, e o
        // download so falharia depois, no site que exige o header.
        let registros = json_para_registros(JSON_0_7_X);
        let itens = replay(&registros);
        let com_referer = itens.iter().find(|i| i.id == 7).expect("item 7");
        assert_eq!(
            com_referer.referer.as_deref(),
            Some("https://exemplo.com/pagina")
        );
    }

    #[test]
    fn migracao_preserva_todos_os_campos_do_item() {
        let itens = replay(&json_para_registros(JSON_0_7_X));
        let i = itens.iter().find(|i| i.id == 7).expect("item 7");
        assert_eq!(i.url, "https://exemplo.com/b");
        assert_eq!(i.title, "Segundo");
        assert_eq!(i.platform, "youtube");
        assert_eq!(i.output_dir, "/downloads");
        assert_eq!(i.download_mode.as_deref(), Some("audio"));
        assert_eq!(i.quality.as_deref(), Some("720p"));
        assert_eq!(i.format_id.as_deref(), Some("140"));
    }

    #[test]
    fn campos_opcionais_ausentes_nao_quebram_a_migracao() {
        // O item 2 do recorte nao tem download_mode, quality, format_id nem
        // referer — arquivo de quem so usou os padroes.
        let itens = replay(&json_para_registros(JSON_0_7_X));
        let i = itens.iter().find(|i| i.id == 2).expect("item 2");
        assert_eq!(i.platform, "instagram");
        assert!(i.quality.is_none());
        assert!(i.referer.is_none());
    }

    #[test]
    fn ordem_da_fila_sobrevive_a_migracao() {
        // O JSON guardava um mapa sem ordem. Ordenar por id e a unica escolha
        // que nao embaralha a fila de quem atualizar.
        let itens = replay(&json_para_registros(JSON_0_7_X));
        assert_eq!(itens.len(), 2);
        assert_eq!(itens[0].id, 2, "o menor id vem primeiro");
        assert_eq!(itens[1].id, 7);
        assert_eq!(itens[0].position, 0);
        assert_eq!(itens[1].position, 1);
    }

    #[test]
    fn json_corrompido_nao_derruba_o_boot() {
        // Um arquivo ilegivel nao pode impedir o app de subir; a fila perdida e
        // ruim, o app que nao abre e pior.
        assert!(json_para_registros("{ isto nao e json").is_empty());
        assert!(json_para_registros("").is_empty());
    }

    #[test]
    fn item_removido_some_do_replay() {
        let mut registros = json_para_registros(JSON_0_7_X);
        registros.push(WalRecord::Removed { id: 7 });
        let itens = replay(&registros);
        assert_eq!(itens.len(), 1);
        assert_eq!(itens[0].id, 2);
    }
}

#[cfg(test)]
mod discard_tests {
    use super::*;

    // Os dois testes abaixo mexem no store global e rodam em paralelo sob
    // `cargo test`: sem serializacao, o `discard_pending` de um apaga o item
    // que o outro acabou de inserir e o teste falha de forma intermitente.
    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn test_lock() -> std::sync::MutexGuard<'static, ()> {
        TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn item(id: u64) -> RecoveryItem {
        RecoveryItem {
            id,
            url: format!("https://example.com/{id}"),
            title: format!("video {id}"),
            platform: "youtube".into(),
            output_dir: "/downloads".into(),
            download_mode: None,
            quality: None,
            format_id: None,
            audio_selection: None,
            referer: None,
        }
    }

    #[test]
    fn remove_pending_item_so_remove_quem_existe() {
        let _guard = test_lock();
        test_data_dir();
        // Ids unicos deste teste: o store e global e outros testes podem
        // estar escrevendo nele em paralelo.
        const ID: u64 = 8_700_001;
        lock_store().insert(ID, item(ID));
        assert!(remove_pending_item(ID), "existia, devia remover");
        assert!(!lock_store().contains_key(&ID));
        assert!(!remove_pending_item(ID), "segunda remocao nao existe");
    }

    #[test]
    fn discard_pending_apaga_o_item_e_o_wal() {
        let _guard = test_lock();
        let dir = test_data_dir().clone();
        const ID: u64 = 8_700_002;
        persist(item(ID));
        assert!(lock_store().contains_key(&ID));

        discard_pending();

        assert!(!lock_store().contains_key(&ID));
        // O arquivo WAL some junto — mas outro teste em paralelo pode
        // recria-lo com um append inocuo, entao o que se afirma e o conteudo:
        // replay de disco nao devolve o item.
        let wal = dir.join(WAL_FILE);
        if let Ok(contents) = std::fs::read_to_string(&wal) {
            let (records, _) = crate::core::queue_wal::decode_log(&contents);
            assert!(
                crate::core::queue_wal::replay(&records)
                    .iter()
                    .all(|r| r.id != ID),
                "item descartado voltou do disco"
            );
        }
    }
}
