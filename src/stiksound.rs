//! Native StikSound + MyInstants studio, Direct WhatsApp Number helper, and
//! Brazilian PIX EMV payload generator.
//!
//! Inspired by `SilverFeit/StikSound` (MIT / Apache-2.0), implemented 100%
//! natively in Rust for Cloud Zap without any browser or external runtime.

use image::{DynamicImage, GenericImageView, ImageFormat, imageops::FilterType};
use std::io::Cursor;

/// Maximum allowed MyInstants audio download size (25 MB).
pub const MAX_MYINSTANTS_BYTES: usize = 25 * 1024 * 1024;

/// A sound item returned from a MyInstants search or direct URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MyInstantsItem {
    pub title: String,
    pub mp3_url: String,
}

/// Validates that a URL is an HTTPS link on `myinstants.com` or `www.myinstants.com`
/// with no embedded credentials or non-standard ports.
pub fn is_safe_myinstants_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    let Some(rest) = trimmed.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return false;
    }
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if let Some(p) = port {
        if p != "443" {
            return false;
        }
    }
    matches!(host, "myinstants.com" | "www.myinstants.com")
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push('+'),
            _ => {
                use std::fmt::Write as _;
                let _ = write!(&mut out, "%{b:02X}");
            }
        }
    }
    out
}

/// Searches MyInstants (`https://www.myinstants.com/pt/search/?name=...`) and
/// extracts `(title, mp3_url)` pairs from the page's `play('/media/sounds/...')` buttons.
pub fn search_myinstants(query: &str) -> Result<Vec<MyInstantsItem>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let encoded = url_encode(q);
    let search_url = format!("https://www.myinstants.com/pt/search/?name={encoded}");
    let mut res = ureq::get(&search_url)
        .header("User-Agent", "CloudZap/0.1")
        .call()
        .map_err(|e| format!("Falha ao consultar MyInstants: {e}"))?;
    let html = res
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Falha ao ler resposta do MyInstants: {e}"))?;
    Ok(parse_myinstants_html(&html))
}

/// Parses MyInstants HTML for `play('/media/sounds/...mp3', ...)` calls.
pub fn parse_myinstants_html(html: &str) -> Vec<MyInstantsItem> {
    let mut items = Vec::new();
    let mut rest = html;
    while let Some(idx) = rest.find("play('") {
        rest = &rest[idx + 6..];
        let Some(end_path) = rest.find('\'') else {
            break;
        };
        let path = &rest[..end_path];
        rest = &rest[end_path + 1..];
        if !path.starts_with("/media/sounds/") || !path.ends_with(".mp3") {
            continue;
        }
        let mp3_url = format!("https://www.myinstants.com{path}");
        // Try to extract the human title from the third quoted argument or fallback to filename
        let title = extract_title_from_slug(path);
        if !items.iter().any(|existing: &MyInstantsItem| existing.mp3_url == mp3_url) {
            items.push(MyInstantsItem { title, mp3_url });
        }
        if items.len() >= 24 {
            break;
        }
    }
    items
}

fn extract_title_from_slug(path: &str) -> String {
    let file = path
        .rsplit('/')
        .next()
        .unwrap_or("som.mp3")
        .trim_end_matches(".mp3");
    let cleaned = file.replace(['-', '_'], " ");
    let mut chars = cleaned.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => "Som MyInstants".to_owned(),
    }
}

/// Downloads an MP3 from a MyInstants page URL or direct `/media/sounds/...mp3` URL.
pub fn download_myinstants_audio(url_or_page: &str) -> Result<(String, Vec<u8>), String> {
    let trimmed = url_or_page.trim();
    if !is_safe_myinstants_url(trimmed) {
        return Err("URL recusada por segurança: use um link https://www.myinstants.com/...".into());
    }
    let mp3_url = if trimmed.ends_with(".mp3") {
        trimmed.to_owned()
    } else {
        let mut page_res = ureq::get(trimmed)
            .header("User-Agent", "CloudZap/0.1")
            .call()
            .map_err(|e| format!("Falha ao abrir página do MyInstants: {e}"))?;
        let html = page_res
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())?;
        parse_myinstants_html(&html)
            .into_iter()
            .next()
            .map(|item| item.mp3_url)
            .ok_or_else(|| "Nenhum áudio .mp3 encontrado nessa página do MyInstants".to_owned())?
    };

    if !is_safe_myinstants_url(&mp3_url) {
        return Err("URL do áudio MyInstants inválida".into());
    }
    let title = extract_title_from_slug(&mp3_url);
    let mut res = ureq::get(&mp3_url)
        .header("User-Agent", "CloudZap/0.1")
        .call()
        .map_err(|e| format!("Falha ao baixar áudio do MyInstants: {e}"))?;
    let bytes = res
        .body_mut()
        .with_config()
        .limit(MAX_MYINSTANTS_BYTES as u64)
        .read_to_vec()
        .map_err(|e| format!("Falha ao ler bytes do áudio: {e}"))?;
    if bytes.is_empty() {
        return Err("O áudio retornado está vazio".into());
    }
    Ok((title, bytes))
}

/// Crops an arbitrary image to a 1:1 square (`pan_x`, `pan_y` in `-1.0..=1.0`)
/// and scales it down to at most `512x512` (even dimensions, never artificially upscaled),
/// returning the PNG bytes and `(width, height, rgba8)` for preview.
pub fn crop_square_sticker(
    img: &DynamicImage,
    pan_x: f32,
    pan_y: f32,
) -> Result<(Vec<u8>, u32, u32, Vec<u8>), String> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err("Imagem vazia".into());
    }
    let side = w.min(h);
    let max_dx = w.saturating_sub(side);
    let max_dy = h.saturating_sub(side);
    let norm_x = ((pan_x.clamp(-1.0, 1.0) + 1.0) * 0.5).clamp(0.0, 1.0);
    let norm_y = ((pan_y.clamp(-1.0, 1.0) + 1.0) * 0.5).clamp(0.0, 1.0);
    let x = ((max_dx as f32) * norm_x).round() as u32;
    let y = ((max_dy as f32) * norm_y).round() as u32;

    let cropped = img.crop_imm(x, y, side, side);
    let target_side = side.min(512);
    // Round to even dimension >= 2 for video/sticker encoder compatibility.
    let target_side = (target_side & !1).max(2);
    let resized = if target_side != side {
        cropped.resize_exact(target_side, target_side, FilterType::Lanczos3)
    } else {
        cropped
    };
    let rgba = resized.to_rgba8();
    let mut webp_bytes = Vec::new();
    resized
        .write_to(&mut Cursor::new(&mut webp_bytes), ImageFormat::WebP)
        .map_err(|e| format!("Falha ao codificar imagem WebP do sticker: {e}"))?;
    Ok((webp_bytes, target_side, target_side, rgba.into_raw()))
}

/// Target sample rate for StikSound MP4 AAC audio (44.1 kHz stereo — universal Meta/WhatsApp).
pub const STIKSOUND_SAMPLE_RATE: u32 = 44_100;
/// Target channel count for StikSound MP4 AAC audio.
pub const STIKSOUND_CHANNELS: u16 = 2;

/// Decodes arbitrary audio bytes (MP3, WAV, OGG, M4A/MP4) using `rodio`,
/// resamples to 44.1 kHz stereo 16-bit PCM, trims to `max_duration_secs`
/// (with a smooth 80 ms fade-out when truncated), and pads very short clips
/// to at least 1.0 s so WhatsApp accepts the resulting video.
pub fn decode_and_trim_audio_pcm(
    audio_bytes: &[u8],
    max_duration_secs: u8,
) -> Result<(Vec<i16>, f32), String> {
    use rodio::Source as _;

    if audio_bytes.is_empty() {
        return Err("Áudio vazio".into());
    }
    let decoder = rodio::Decoder::new(Cursor::new(audio_bytes.to_vec()))
        .map_err(|e| format!("Não foi possível decodificar o áudio: {e}"))?;
    let src_rate = decoder.sample_rate().get().max(1);
    let src_channels = decoder.channels().get().max(1) as usize;
    let max_secs = max_duration_secs.clamp(1, 30) as usize;

    // Read slightly more than needed in source samples so we never allocate unbounded RAM
    // on huge files (e.g., a 10-minute MP3).
    let max_src_frames = (src_rate as usize) * max_secs + (src_rate as usize);
    let max_src_samples = max_src_frames.saturating_mul(src_channels);

    let mut stereo_src: Vec<[f32; 2]> = Vec::new();
    let mut iter = decoder.take(max_src_samples);
    while let Some(first) = iter.next() {
        let left = first;
        let right = if src_channels >= 2 {
            let r = iter.next().unwrap_or(left);
            for _ in 2..src_channels {
                let _ = iter.next();
            }
            r
        } else {
            left
        };
        stereo_src.push([left, right]);
    }

    if stereo_src.is_empty() {
        return Err("O arquivo de áudio não contém amostras reproduzíveis".into());
    }

    // Linear resample from `src_rate` -> 44_100 Hz.
    let dst_rate = STIKSOUND_SAMPLE_RATE as f64;
    let ratio = (src_rate as f64) / dst_rate;
    let raw_dst_frames = ((stereo_src.len() as f64) / ratio).round() as usize;
    let max_dst_frames = (STIKSOUND_SAMPLE_RATE as usize) * max_secs;
    let min_dst_frames = STIKSOUND_SAMPLE_RATE as usize; // >= 1.0 s
    let truncated = raw_dst_frames > max_dst_frames;
    let target_frames = raw_dst_frames.min(max_dst_frames).max(min_dst_frames);

    let mut pcm: Vec<i16> = Vec::with_capacity(target_frames * 2);
    let fade_frames = ((STIKSOUND_SAMPLE_RATE as usize) * 80) / 1000; // 80 ms fade-out on trim
    let src_last = stereo_src.len() - 1;

    for i in 0..target_frames {
        let (mut l, mut r) = if i < raw_dst_frames {
            let pos = (i as f64) * ratio;
            let idx = (pos.floor() as usize).min(src_last);
            let next = (idx + 1).min(src_last);
            let frac = (pos - (idx as f64)) as f32;
            let a = stereo_src[idx];
            let b = stereo_src[next];
            (a[0] + (b[0] - a[0]) * frac, a[1] + (b[1] - a[1]) * frac)
        } else {
            (0.0, 0.0)
        };

        if truncated && i + fade_frames >= target_frames {
            let rem = target_frames.saturating_sub(i);
            let gain = (rem as f32) / (fade_frames as f32);
            l *= gain;
            r *= gain;
        }

        let to_i16 = |s: f32| -> i16 { (s.clamp(-1.0, 1.0) * 32767.0).round() as i16 };
        pcm.push(to_i16(l));
        pcm.push(to_i16(r));
    }

    let duration_secs = (target_frames as f32) / (STIKSOUND_SAMPLE_RATE as f32);
    Ok((pcm, duration_secs))
}

/// Builds a Meta/WhatsApp-compliant 1:1 MP4 (`H.264 + AAC-LC`) combining the
/// cropped `width x height` RGBA sticker frame with the trimmed audio track.
/// Returns `(mp4_bytes, duration_seconds)`.
pub fn build_stiksound_mp4(
    rgba: &[u8],
    width: u32,
    height: u32,
    audio_bytes: &[u8],
    max_duration_secs: u8,
) -> Result<(Vec<u8>, u32), String> {
    if width < 2 || height < 2 || (width & 1) != 0 || (height & 1) != 0 {
        return Err("Dimensões do vídeo devem ser pares (>= 2x2)".into());
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| "Dimensões inválidas".to_owned())?;
    if rgba.len() != expected {
        return Err("Buffer RGBA com tamanho incompatível".into());
    }

    let (pcm, duration_secs) = decode_and_trim_audio_pcm(audio_bytes, max_duration_secs)?;
    let mp4_bytes = encode_mp4_native(rgba, width, height, &pcm)?;
    let secs = duration_secs.round().max(1.0) as u32;
    Ok((mp4_bytes, secs))
}

#[cfg(not(windows))]
fn encode_mp4_native(
    _rgba: &[u8],
    _width: u32,
    _height: u32,
    _pcm: &[i16],
) -> Result<Vec<u8>, String> {
    Err("A geração nativa de MP4 (H.264 + AAC) requer Windows Media Foundation".into())
}

#[cfg(windows)]
fn encode_mp4_native(
    rgba: &[u8],
    width: u32,
    height: u32,
    pcm: &[i16],
) -> Result<Vec<u8>, String> {
    use windows::Win32::Media::MediaFoundation::{
        IMFMediaBuffer, IMFMediaType, IMFSample, IMFSinkWriter, MF_MT_AAC_AUDIO_PROFILE_LEVEL_INDICATION,
        MF_MT_AAC_PAYLOAD_TYPE, MF_MT_ALL_SAMPLES_INDEPENDENT, MF_MT_AUDIO_AVG_BYTES_PER_SECOND,
        MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_BLOCK_ALIGNMENT, MF_MT_AUDIO_NUM_CHANNELS,
        MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_AVG_BITRATE, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE,
        MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_MPEG2_PROFILE,
        MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS,
        MF_TRANSCODE_CONTAINERTYPE, MF_VERSION, MFAudioFormat_AAC, MFAudioFormat_PCM,
        MFCreateAttributes, MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample,
        MFCreateSinkWriterFromURL, MFMediaType_Audio, MFMediaType_Video, MFShutdown, MFStartup,
        MFSTARTUP_LITE, MFTranscodeContainerType_MPEG4, MFVideoFormat_H264, MFVideoFormat_RGB32,
        MFVideoInterlace_Progressive,
    };
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    use windows::core::HSTRING;

    fn pack_u64(hi: u32, lo: u32) -> u64 {
        ((hi as u64) << 32) | (lo as u64)
    }

    struct ComMfGuard {
        com_inited: bool,
        mf_inited: bool,
    }
    impl Drop for ComMfGuard {
        fn drop(&mut self) {
            unsafe {
                if self.mf_inited {
                    let _ = MFShutdown();
                }
                if self.com_inited {
                    CoUninitialize();
                }
            }
        }
    }

    // Convert RGBA8 to top-down RGB32 (BGRA in memory, alpha composited over dark matte).
    let pixel_count = (width as usize) * (height as usize);
    let mut bgra = Vec::with_capacity(pixel_count * 4);
    for px in rgba.chunks_exact(4) {
        let a = px[3] as u32;
        let bg = 18_u32; // clean dark WhatsApp-like matte for transparent stickers
        let r = ((px[0] as u32 * a + bg * (255 - a)) / 255) as u8;
        let g = ((px[1] as u32 * a + bg * (255 - a)) / 255) as u8;
        let b = ((px[2] as u32 * a + bg * (255 - a)) / 255) as u8;
        bgra.push(b);
        bgra.push(g);
        bgra.push(r);
        bgra.push(0xFF);
    }

    let tmp_dir = tempfile::Builder::new()
        .prefix("cloudzap-stiksound-")
        .tempdir()
        .map_err(|e| format!("Falha ao criar diretório temporário MP4: {e}"))?;
    let out_path = tmp_dir.path().join("stiksound.mp4");

    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let com_inited = hr.is_ok();
        let mut guard = ComMfGuard {
            com_inited,
            mf_inited: false,
        };

        MFStartup(MF_VERSION, MFSTARTUP_LITE)
            .map_err(|e| format!("Falha ao iniciar Windows Media Foundation: {e}"))?;
        guard.mf_inited = true;

        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 2)
            .map_err(|e| format!("Falha ao criar atributos do SinkWriter: {e}"))?;
        let attrs = attrs.ok_or_else(|| "Atributos do SinkWriter nulos".to_owned())?;
        attrs
            .SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)
            .map_err(|e| format!("Falha ao configurar container MPEG4: {e}"))?;
        let _ = attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1);

        let url = HSTRING::from(out_path.as_os_str());
        let writer: IMFSinkWriter = MFCreateSinkWriterFromURL(&url, None, &attrs)
            .map_err(|e| format!("Falha ao criar SinkWriter MP4: {e}"))?;

        // --- Stream 0: H.264 Video (512x512 @ 10 fps) ---
        const FPS: u32 = 10;
        let video_out: IMFMediaType = MFCreateMediaType()
            .map_err(|e| format!("Falha ao criar tipo de saída de vídeo: {e}"))?;
        video_out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|e| e.to_string())?;
        video_out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).map_err(|e| e.to_string())?;
        video_out.SetUINT32(&MF_MT_AVG_BITRATE, 800_000).map_err(|e| e.to_string())?;
        video_out
            .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
            .map_err(|e| e.to_string())?;
        video_out.SetUINT64(&MF_MT_FRAME_SIZE, pack_u64(width, height)).map_err(|e| e.to_string())?;
        video_out.SetUINT64(&MF_MT_FRAME_RATE, pack_u64(FPS, 1)).map_err(|e| e.to_string())?;
        video_out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack_u64(1, 1)).map_err(|e| e.to_string())?;
        // eAVEncH264VProfile_Base = 66 (widest WhatsApp Android/iOS/Web compatibility)
        let _ = video_out.SetUINT32(&MF_MT_MPEG2_PROFILE, 66);

        let video_stream = writer
            .AddStream(&video_out)
            .map_err(|e| format!("Falha ao adicionar trilha H.264: {e}"))?;

        let video_in: IMFMediaType = MFCreateMediaType()
            .map_err(|e| format!("Falha ao criar tipo de entrada de vídeo: {e}"))?;
        video_in.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|e| e.to_string())?;
        video_in.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(|e| e.to_string())?;
        video_in
            .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
            .map_err(|e| e.to_string())?;
        video_in.SetUINT64(&MF_MT_FRAME_SIZE, pack_u64(width, height)).map_err(|e| e.to_string())?;
        video_in.SetUINT64(&MF_MT_FRAME_RATE, pack_u64(FPS, 1)).map_err(|e| e.to_string())?;
        video_in.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack_u64(1, 1)).map_err(|e| e.to_string())?;
        video_in.SetUINT32(&MF_MT_DEFAULT_STRIDE, width * 4).map_err(|e| e.to_string())?;
        video_in.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1).map_err(|e| e.to_string())?;

        writer
            .SetInputMediaType(video_stream, &video_in, None)
            .map_err(|e| format!("Falha ao configurar entrada RGB32: {e}"))?;

        // --- Stream 1: AAC-LC Audio (44.1 kHz, Stereo, 128 kbps) ---
        let audio_out: IMFMediaType = MFCreateMediaType()
            .map_err(|e| format!("Falha ao criar tipo de saída de áudio: {e}"))?;
        audio_out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(|e| e.to_string())?;
        audio_out.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC).map_err(|e| e.to_string())?;
        audio_out
            .SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, STIKSOUND_CHANNELS as u32)
            .map_err(|e| e.to_string())?;
        audio_out
            .SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, STIKSOUND_SAMPLE_RATE)
            .map_err(|e| e.to_string())?;
        audio_out.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(|e| e.to_string())?;
        audio_out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 16_000).map_err(|e| e.to_string())?;
        audio_out.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0).map_err(|e| e.to_string())?;
        audio_out
            .SetUINT32(&MF_MT_AAC_AUDIO_PROFILE_LEVEL_INDICATION, 0x29)
            .map_err(|e| e.to_string())?;

        let audio_stream = writer
            .AddStream(&audio_out)
            .map_err(|e| format!("Falha ao adicionar trilha AAC: {e}"))?;

        let audio_in: IMFMediaType = MFCreateMediaType()
            .map_err(|e| format!("Falha ao criar tipo de entrada PCM: {e}"))?;
        let block_align = (STIKSOUND_CHANNELS as u32) * 2;
        audio_in.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(|e| e.to_string())?;
        audio_in.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM).map_err(|e| e.to_string())?;
        audio_in
            .SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, STIKSOUND_CHANNELS as u32)
            .map_err(|e| e.to_string())?;
        audio_in
            .SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, STIKSOUND_SAMPLE_RATE)
            .map_err(|e| e.to_string())?;
        audio_in.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(|e| e.to_string())?;
        audio_in.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, block_align).map_err(|e| e.to_string())?;
        audio_in
            .SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, STIKSOUND_SAMPLE_RATE * block_align)
            .map_err(|e| e.to_string())?;

        writer
            .SetInputMediaType(audio_stream, &audio_in, None)
            .map_err(|e| format!("Falha ao configurar entrada PCM: {e}"))?;

        writer
            .BeginWriting()
            .map_err(|e| format!("Falha ao iniciar escrita do MP4: {e}"))?;

        // Write video and audio samples interleaved in ~100 ms chunks.
        let total_audio_frames = pcm.len() / (STIKSOUND_CHANNELS as usize);
        let frame_dur_hns: i64 = 10_000_000 / (FPS as i64); // 100 ms in 100-ns units
        let total_dur_hns: i64 =
            ((total_audio_frames as i128) * 10_000_000 / (STIKSOUND_SAMPLE_RATE as i128)) as i64;
        let total_video_frames = ((total_dur_hns + frame_dur_hns - 1) / frame_dur_hns).max(1) as usize;
        let audio_chunk_frames = (STIKSOUND_SAMPLE_RATE as usize) / (FPS as usize); // 4410 frames = 100 ms

        let mut v_idx: usize = 0;
        let mut a_frame: usize = 0;

        while v_idx < total_video_frames || a_frame < total_audio_frames {
            if v_idx < total_video_frames {
                let sample: IMFSample = MFCreateSample().map_err(|e| e.to_string())?;
                let buffer: IMFMediaBuffer =
                    MFCreateMemoryBuffer(bgra.len() as u32).map_err(|e| e.to_string())?;
                let mut ptr = std::ptr::null_mut();
                buffer.Lock(&mut ptr, None, None).map_err(|e| e.to_string())?;
                std::ptr::copy_nonoverlapping(bgra.as_ptr(), ptr, bgra.len());
                buffer.Unlock().map_err(|e| e.to_string())?;
                buffer.SetCurrentLength(bgra.len() as u32).map_err(|e| e.to_string())?;
                sample.AddBuffer(&buffer).map_err(|e| e.to_string())?;
                sample.SetSampleTime((v_idx as i64) * frame_dur_hns).map_err(|e| e.to_string())?;
                sample.SetSampleDuration(frame_dur_hns).map_err(|e| e.to_string())?;
                writer
                    .WriteSample(video_stream, &sample)
                    .map_err(|e| format!("Falha ao gravar frame de vídeo: {e}"))?;
                v_idx += 1;
            }

            if a_frame < total_audio_frames {
                let end_frame = (a_frame + audio_chunk_frames).min(total_audio_frames);
                let chunk_frames = end_frame - a_frame;
                let sample_slice =
                    &pcm[a_frame * (STIKSOUND_CHANNELS as usize)..end_frame * (STIKSOUND_CHANNELS as usize)];
                let byte_len = sample_slice.len() * 2;

                let sample: IMFSample = MFCreateSample().map_err(|e| e.to_string())?;
                let buffer: IMFMediaBuffer =
                    MFCreateMemoryBuffer(byte_len as u32).map_err(|e| e.to_string())?;
                let mut ptr = std::ptr::null_mut();
                buffer.Lock(&mut ptr, None, None).map_err(|e| e.to_string())?;
                let dst = std::slice::from_raw_parts_mut(ptr, byte_len);
                for (i, &s) in sample_slice.iter().enumerate() {
                    let le = s.to_le_bytes();
                    dst[i * 2] = le[0];
                    dst[i * 2 + 1] = le[1];
                }
                buffer.Unlock().map_err(|e| e.to_string())?;
                buffer.SetCurrentLength(byte_len as u32).map_err(|e| e.to_string())?;
                sample.AddBuffer(&buffer).map_err(|e| e.to_string())?;

                let pts_hns = ((a_frame as i128) * 10_000_000 / (STIKSOUND_SAMPLE_RATE as i128)) as i64;
                let dur_hns = ((chunk_frames as i128) * 10_000_000 / (STIKSOUND_SAMPLE_RATE as i128)) as i64;
                sample.SetSampleTime(pts_hns).map_err(|e| e.to_string())?;
                sample.SetSampleDuration(dur_hns).map_err(|e| e.to_string())?;
                writer
                    .WriteSample(audio_stream, &sample)
                    .map_err(|e| format!("Falha ao gravar áudio AAC: {e}"))?;
                a_frame = end_frame;
            }
        }

        writer
            .Finalize()
            .map_err(|e| format!("Falha ao finalizar MP4: {e}"))?;
        drop(writer);
        drop(guard);
    }

    let bytes = std::fs::read(&out_path)
        .map_err(|e| format!("Falha ao ler MP4 gerado: {e}"))?;
    if bytes.len() < 128 {
        return Err("MP4 gerado está vazio ou inválido".into());
    }
    Ok((bytes, ))
        .map(|(b,)| b)
}

/// Normalizes a typed phone number (e.g. `"11 99999-8888"` or `"+55 (11) 99999-8888"`)
/// into a canonical WhatsApp JID (`"5511999998888@s.whatsapp.net"`).
/// Automatically prepends Brazil's country code (`55`) for 10- or 11-digit local numbers.
pub fn normalize_phone_to_jid(input: &str) -> Option<String> {
    let digits: String = input.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 10 || digits.len() > 15 {
        return None;
    }
    let full = if (digits.len() == 10 || digits.len() == 11) && !digits.starts_with("55") {
        format!("55{digits}")
    } else {
        digits
    };
    Some(format!("{full}@s.whatsapp.net"))
}

/// Generates an official Banco Central do Brasil PIX Copia e Cola (EMV BR Code) payload
/// with CRC16-CCITT (`0xFFFF`, polynomial `0x1021`).
pub fn generate_pix_brcode(
    pix_key: &str,
    merchant_name: &str,
    merchant_city: &str,
    amount_brl: Option<f64>,
    description: Option<&str>,
) -> Option<String> {
    let key = pix_key.trim();
    if key.is_empty() {
        return None;
    }
    fn tlv(id: &str, value: &str) -> String {
        format!("{id}{:02}{value}", value.len())
    }

    let gui = tlv("00", "br.gov.bcb.pix");
    let key_field = tlv("01", key);
    let desc_field = description
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(|d| {
            let clean: String = d.chars().filter(|c| c.is_ascii() && !c.is_control()).take(25).collect();
            tlv("02", &clean)
        })
        .unwrap_or_default();
    let merchant_account = tlv("26", &format!("{gui}{key_field}{desc_field}"));

    let name_clean: String = merchant_name
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
        .take(25)
        .collect();
    let name_str = if name_clean.is_empty() { "CLOUD ZAP" } else { &name_clean };

    let city_clean: String = merchant_city
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
        .take(15)
        .collect();
    let city_str = if city_clean.is_empty() { "BRASIL" } else { &city_clean };

    let mut payload = String::new();
    payload.push_str(&tlv("00", "01")); // Payload Format Indicator
    payload.push_str(&merchant_account);
    payload.push_str(&tlv("52", "0000")); // MCC
    payload.push_str(&tlv("53", "986")); // Currency BRL (986)
    if let Some(amt) = amount_brl.filter(|a| *a > 0.0) {
        payload.push_str(&tlv("54", &format!("{amt:.2}")));
    }
    payload.push_str(&tlv("58", "BR"));
    payload.push_str(&tlv("59", name_str));
    payload.push_str(&tlv("60", city_str));
    payload.push_str(&tlv("62", &tlv("05", "***"))); // Additional Data Field (TxID)
    payload.push_str("6304"); // CRC16 tag + length

    let crc = crc16_ccitt(payload.as_bytes());
    payload.push_str(&format!("{crc:04X}"));
    Some(payload)
}

fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &byte in data {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_myinstants_urls_strictly() {
        assert!(is_safe_myinstants_url(
            "https://www.myinstants.com/pt/instant/vine-boom-sound-70972/"
        ));
        assert!(is_safe_myinstants_url(
            "https://myinstants.com/media/sounds/vine-boom.mp3"
        ));
        assert!(!is_safe_myinstants_url("http://www.myinstants.com/test.mp3"));
        assert!(!is_safe_myinstants_url("https://evil.com/myinstants.com.mp3"));
        assert!(!is_safe_myinstants_url(
            "https://user:pass@www.myinstants.com/test.mp3"
        ));
        assert!(!is_safe_myinstants_url(
            "https://www.myinstants.com:8443/test.mp3"
        ));
    }

    #[test]
    fn parses_myinstants_play_buttons() {
        let html = r#"
            <button onclick="play('/media/sounds/cavalo-ratinho.mp3', 'loader', 'cavalo')">Cavalo</button>
            <button onclick="play('/media/sounds/pare.mp3', 'loader', 'pare')">Pare!</button>
        "#;
        let items = parse_myinstants_html(html);
        assert_eq!(items.len(), 2);
        assert_eq!(
            items[0].mp3_url,
            "https://www.myinstants.com/media/sounds/cavalo-ratinho.mp3"
        );
        assert_eq!(items[0].title, "Cavalo ratinho");
    }

    #[test]
    fn normalizes_brazilian_and_international_phone_numbers() {
        assert_eq!(
            normalize_phone_to_jid("(11) 98765-4321"),
            Some("5511987654321@s.whatsapp.net".to_owned())
        );
        assert_eq!(
            normalize_phone_to_jid("+55 21 99999-0000"),
            Some("5521999990000@s.whatsapp.net".to_owned())
        );
        assert!(normalize_phone_to_jid("123").is_none());
    }

    #[test]
    fn generates_valid_pix_brcode_with_crc16() {
        let code = generate_pix_brcode(
            "heber@pricedev.com.br",
            "Heber Freitas",
            "Sao Paulo",
            Some(49.90),
            Some("Cloud Zap"),
        )
        .unwrap();
        assert!(code.starts_with("00020126"));
        assert!(code.contains("br.gov.bcb.pix"));
        assert!(code.contains("540549.90"));
        assert!(code.contains("6304"));
        assert_eq!(code.len(), code.find("6304").unwrap() + 8);
    }

    fn synthetic_wav(secs: f32, sample_rate: u32) -> Vec<u8> {
        let frames = (secs * sample_rate as f32) as u32;
        let data_size = frames * 2; // mono 16-bit
        let mut wav = Vec::with_capacity(44 + data_size as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_size).to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&1u16.to_le_bytes()); // mono
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_size.to_le_bytes());
        for i in 0..frames {
            let t = (i as f32) / (sample_rate as f32);
            let s = ((t * 440.0 * std::f32::consts::TAU).sin() * 12000.0) as i16;
            wav.extend_from_slice(&s.to_le_bytes());
        }
        wav
    }

    #[test]
    fn trims_long_audio_to_max_duration() {
        let wav = synthetic_wav(7.0, 22_050);
        let (pcm, secs) = decode_and_trim_audio_pcm(&wav, 5).expect("decode wav");
        assert!((secs - 5.0).abs() < 0.05, "expected ~5.0s, got {secs}");
        assert_eq!(pcm.len(), (STIKSOUND_SAMPLE_RATE as usize) * 5 * 2);
    }

    #[cfg(windows)]
    #[test]
    fn builds_meta_compliant_h264_aac_mp4_512x512() {
        let width = 512u32;
        let height = 512u32;
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        for y in 0..height {
            for x in 0..width {
                let idx = ((y * width + x) * 4) as usize;
                if y < height / 2 {
                    // Top half red
                    rgba[idx] = 230;
                    rgba[idx + 1] = 30;
                    rgba[idx + 2] = 30;
                    rgba[idx + 3] = 255;
                } else {
                    // Bottom half blue
                    rgba[idx] = 30;
                    rgba[idx + 1] = 80;
                    rgba[idx + 2] = 230;
                    rgba[idx + 3] = 255;
                }
            }
        }
        let wav = synthetic_wav(7.0, 44_100);
        let (mp4_bytes, secs) =
            build_stiksound_mp4(&rgba, width, height, &wav, 5).expect("build mp4");
        assert_eq!(secs, 5);

        // Verify with mp4::Mp4Reader (same demuxer used by Cloud Zap & WhatsApp checks)
        let reader = mp4::Mp4Reader::read_header(Cursor::new(&mp4_bytes), mp4_bytes.len() as u64)
            .expect("valid mp4 header");
        let mut has_h264 = false;
        let mut has_aac = false;
        for track in reader.tracks().values() {
            match track.media_type() {
                Ok(mp4::MediaType::H264) => {
                    has_h264 = true;
                    assert_eq!(track.width(), 512);
                    assert_eq!(track.height(), 512);
                }
                Ok(mp4::MediaType::AAC) => {
                    has_aac = true;
                }
                _ => {}
            }
        }
        assert!(has_h264, "MP4 must have an H.264 video track");
        assert!(has_aac, "MP4 must have an AAC audio track");

        // Verify WhatsApp poster extraction & top-down orientation (not upside-down!)
        let poster = crate::animation::poster(&mp4_bytes).expect("poster from mp4");
        assert_eq!(poster.width, 512);
        assert_eq!(poster.height, 512);
        assert!((4..=6).contains(&poster.seconds), "poster seconds={}", poster.seconds);
        let pic = poster.picture.expect("poster frame");
        let (pw, ph) = (pic.width(), pic.height());
        let top_px = pic.get_pixel(pw / 2, ph / 4);
        let bot_px = pic.get_pixel(pw / 2, (ph * 3) / 4);
        assert!(
            top_px[0] > 150 && top_px[2] < 100,
            "top half should be red (top-down), got {:?}",
            top_px
        );
        assert!(
            bot_px[2] > 150 && bot_px[0] < 100,
            "bottom half should be blue (top-down), got {:?}",
            bot_px
        );
    }
}
