use libreget_core::core::subtitle_merge::{cues_to_srt, parse_cues};
use libreget_core::core::tools::{dub, edge_tts, srt_translate};
use serde::Serialize;

use super::{err, progress, VirtualDirTarget, VirtualSaveTarget};

#[tauri::command]
pub async fn tool_tts_voices() -> Result<Vec<edge_tts::Voice>, String> {
    edge_tts::list_voices().await.map_err(err)
}

#[tauri::command]
pub async fn tool_tts_speak(
    app: tauri::AppHandle,
    opts: edge_tts::TtsOptions,
    output_path: String,
) -> Result<edge_tts::TtsResult, String> {
    let save = VirtualSaveTarget::prepare(&output_path, "tts.mp3")?;
    let mut res = edge_tts::synthesize(opts, save.local_path(), progress(&app))
        .await
        .map_err(err)?;
    if save.is_virtual() {
        let srt = std::path::Path::new(&res.srt_path);
        if srt.is_file() {
            let title = srt
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("tts");
            if let Some(exported_srt) = crate::providers::app_hooks()
                .post_download_export(
                    srt,
                    title,
                    "tools",
                    libreget_core::fs_paths::ANDROID_MEDIA_DEFAULT_URI,
                    false,
                )
                .await
            {
                res.srt_path = exported_srt.to_string_lossy().to_string();
            }
        }
        res.audio_path = save.commit(&app).await?;
    }
    Ok(res)
}

#[derive(Serialize)]
pub struct SrtTranslateOut {
    pub output_path: String,
    pub cues: usize,
    pub failed: usize,
}

/// Traduz um arquivo de legenda inteiro e grava `<nome>.<lang>.srt`.
#[tauri::command]
pub async fn tool_srt_translate(
    app: tauri::AppHandle,
    srt_path: String,
    opts: srt_translate::TranslateOptions,
    bilingual: bool,
    output_path: Option<String>,
) -> Result<SrtTranslateOut, String> {
    let text = tokio::fs::read_to_string(&srt_path).await.map_err(err)?;
    let cues = parse_cues(&text);
    if cues.is_empty() {
        return Err("a legenda esta vazia ou num formato desconhecido".into());
    }
    let target = opts.target_lang.clone();
    let result = srt_translate::translate_cues(&cues, &opts, progress(&app))
        .await
        .map_err(err)?;
    let mut out = result.cues;
    if bilingual {
        for (i, c) in out.iter_mut().enumerate() {
            if cues[i].text != c.text {
                c.text = format!("{}\n{}", c.text, cues[i].text);
            }
        }
    }
    let default_name = {
        let p = std::path::Path::new(&srt_path);
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "legenda".into());
        format!("{}.{}.srt", stem, target)
    };
    let explicit_dest = output_path.filter(|p| !p.trim().is_empty());
    let final_path = match explicit_dest {
        Some(dest) => {
            let save = VirtualSaveTarget::prepare(&dest, &default_name)?;
            tokio::fs::write(save.local_path(), cues_to_srt(&out))
                .await
                .map_err(err)?;
            save.commit(&app).await?
        }
        None if cfg!(target_os = "android") => {
            let save = VirtualSaveTarget::prepare("", &default_name)?;
            tokio::fs::write(save.local_path(), cues_to_srt(&out))
                .await
                .map_err(err)?;
            save.commit(&app).await?
        }
        None => {
            let path = std::path::Path::new(&srt_path)
                .with_file_name(&default_name)
                .to_string_lossy()
                .to_string();
            tokio::fs::write(&path, cues_to_srt(&out))
                .await
                .map_err(err)?;
            path
        }
    };
    Ok(SrtTranslateOut {
        output_path: final_path,
        cues: out.len(),
        failed: result.failed.len(),
    })
}

#[tauri::command]
pub async fn tool_dub(
    app: tauri::AppHandle,
    mut opts: dub::DubOptions,
) -> Result<dub::DubResult, String> {
    let target = VirtualDirTarget::prepare(&opts.output_dir, true)?;
    if target.is_virtual() {
        opts.output_dir = target.local_str();
    }
    let mut res = dub::dub(opts, progress(&app)).await.map_err(err)?;
    if target.is_virtual() {
        res.audio_path = target.export_file(&app, &res.audio_path).await;
        target.export_opt_path(&app, &mut res.video_path).await;
        target.cleanup();
    }
    Ok(res)
}
