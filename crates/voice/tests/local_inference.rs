//! End-to-end real local inference integration test for `crates/voice` (`--features local-runtime`).
//!
//! Marked `#[ignore]` so default CI never requires downloaded model weights. Run locally with:
//! `HOMEFELLOW_VOICE_TEST_DIR=<spike-dir> cargo test -p homefellow-voice --features local-runtime -- --ignored --nocapture`

#![cfg(feature = "local-runtime")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use homefellow_voice::{LocalVoiceRuntime, VadDecision, VoiceError};
use sherpa_onnx::Wave;

#[test]
#[ignore = "requires downloaded voice models pointed to by HOMEFELLOW_VOICE_TEST_DIR"]
fn end_to_end_local_vad_kws_stt_pocket_tts_and_barge_in() {
    let root = PathBuf::from(
        std::env::var("HOMEFELLOW_VOICE_TEST_DIR")
            .expect("set HOMEFELLOW_VOICE_TEST_DIR to the spike directory"),
    );

    let vad_path = root.join("models/vad/silero_vad_v5.onnx");
    let kws_dir = root.join("models/kws/sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01");
    let stt_dir = root.join("models/stt/sherpa-onnx-moonshine-base-en-quantized-2026-02-27");
    let tts_dir = root.join("models/tts/sherpa-onnx-pocket-tts-int8-2026-01-26");

    let mut rt = LocalVoiceRuntime::new(2);
    rt.load_vad(&vad_path).expect("load Silero VAD");
    rt.load_kws(&kws_dir, "Hey Homefellow")
        .expect("load Zipformer KWS");
    rt.load_stt(&stt_dir).expect("load Moonshine Base STT");
    rt.load_tts(&tts_dir).expect("load Pocket TTS");

    let status = rt.status();
    assert!(status.vad_loaded && status.kws_loaded && status.stt_loaded && status.tts_loaded);

    // 1. Real Silero VAD + Zipformer KWS on a spoken "Hey Homefellow" clip.
    let wake_wav = Wave::read(
        root.join("audio/kws_inputs/pos_1_f_clean.wav")
            .to_str()
            .unwrap(),
    )
    .expect("read wake wav");
    assert_eq!(wake_wav.sample_rate(), 16_000);

    let mut saw_speech = false;
    let mut wake_hit = None;
    for chunk in wake_wav.samples().chunks(1600) {
        let dec = rt.process_vad(chunk).expect("vad");
        if matches!(dec, VadDecision::Speech | VadDecision::EndOfSpeech) {
            saw_speech = true;
        }
        if wake_hit.is_none() {
            wake_hit = rt.process_wake_word(chunk).expect("kws");
        }
    }
    assert!(saw_speech, "Silero VAD must detect speech in wake clip");
    assert_eq!(wake_hit.as_deref(), Some("Hey Homefellow"));

    // Negative distractor clip must NOT trigger wake word.
    let neg_wav = Wave::read(
        root.join("audio/kws_inputs/neg_2_clean.wav")
            .to_str()
            .unwrap(),
    )
    .expect("read negative wav");
    for chunk in neg_wav.samples().chunks(1600) {
        assert!(
            rt.process_wake_word(chunk).expect("kws neg").is_none(),
            "negative distractor triggered wake word"
        );
    }

    // 2. Real Moonshine v2 Base STT on a spoken Rivera family query.
    let query_wav = Wave::read(
        root.join("audio/stt_inputs/q1_groomer_clean.wav")
            .to_str()
            .unwrap(),
    )
    .expect("read query wav");
    let transcript = rt.transcribe_pcm(query_wav.samples()).expect("stt");
    println!("Rust Moonshine STT transcript: {transcript:?}");
    let lower = transcript.to_ascii_lowercase();
    assert!(
        lower.contains("biscuit") && lower.contains("groom"),
        "unexpected transcript: {transcript:?}"
    );

    // 3. Real Pocket TTS streaming synthesis (24 kHz PCM chunks).
    let chunks_seen = Arc::new(AtomicUsize::new(0));
    let chunks_cb = chunks_seen.clone();
    let pcm = rt
        .synthesize_stream(
            "Biscuit was last groomed at Paws and Claws on Thursday, March 12.",
            "alba",
            1.0,
            1,
            Arc::new(move |chunk| {
                assert_eq!(chunk.sample_rate_hz, 24_000);
                assert_eq!(chunk.generation, 1);
                chunks_cb.fetch_add(1, Ordering::Relaxed);
                true
            }),
        )
        .expect("pocket tts stream");
    println!(
        "Rust Pocket TTS streamed {} chunks ({:.2}s audio)",
        chunks_seen.load(Ordering::Relaxed),
        pcm.len() as f32 / 24_000.0
    );
    assert!(chunks_seen.load(Ordering::Relaxed) >= 2);
    assert!(pcm.len() > 24_000);

    // 4. Real mid-sentence barge-in cancellation on chunk 1.
    let cancel_count = Arc::new(AtomicUsize::new(0));
    let cancel_cb = cancel_count.clone();
    let cancelled = rt.synthesize_stream(
        "This weekend you have Eli's soccer game Saturday at 9:30 AM and Nora's birthday party on Sunday at 2 PM.",
        "alba",
        1.0,
        2,
        Arc::new(move |_chunk| {
            cancel_cb.fetch_add(1, Ordering::Relaxed);
            false // stop immediately on first chunk
        }),
    );
    assert_eq!(cancelled, Err(VoiceError::Cancelled));
    assert_eq!(cancel_count.load(Ordering::Relaxed), 1);

    // 5. Sequential unload & full release.
    rt.unload_stt();
    assert!(!rt.status().stt_loaded && rt.status().tts_loaded);
    rt.release_all();
    assert!(!rt.status().vad_loaded && !rt.status().tts_loaded);
}
