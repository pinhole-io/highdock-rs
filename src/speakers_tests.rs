use super::*;

struct FixedEmbedder;

impl Embedder for FixedEmbedder {
    fn dim(&self) -> usize {
        2
    }

    fn embed(&self, _audio: &[f32]) -> std::result::Result<Vec<f32>, EmbedderError> {
        Ok(vec![1.0, 0.0])
    }
}

fn line(speaker: &str, start: f64, end: f64, text: &str) -> SpokenLine {
    SpokenLine {
        speaker: speaker.to_string(),
        start_secs: start,
        end_secs: end,
        text: text.to_string(),
    }
}

#[test]
fn four_cpus_run_one_file_and_thirty_two_cpus_run_four() {
    assert_eq!(asr_workers(4, 10), 1);
    assert_eq!(asr_workers(8, 10), 2);
    assert_eq!(asr_workers(32, 10), 4);
    assert_eq!(asr_workers(32, 1), 1);
    assert_eq!(asr_workers(32, 3), 3);
}

#[test]
fn the_same_voice_keeps_its_id_on_the_next_recording() {
    let embedder = FixedEmbedder;
    let mut roster = SpeakerRoster::new();
    let samples = vec![0.0; 16_000];
    let mut first = vec![line("SPEAKER_03", 0.0, 1.0, "alpha")];
    link_speakers(&embedder, &mut roster, &mut first, &samples).unwrap();
    let mut second = vec![line("SPEAKER_00", 0.0, 1.0, "beta")];
    link_speakers(&embedder, &mut roster, &mut second, &samples).unwrap();
    assert_eq!(first[0].speaker, "SPEAKER_00");
    assert_eq!(first[0].text, "alpha");
    assert_eq!(second[0].speaker, "SPEAKER_00");
    assert_eq!(second[0].text, "beta");
    assert_eq!(roster.len(), 1);
}

#[test]
fn two_voices_in_one_file_do_not_share_an_id() {
    let embedder = FixedEmbedder;
    let mut roster = SpeakerRoster::new();
    let samples = vec![0.0; 32_000];
    let mut spoken_lines = vec![
        line("LOCAL_A", 0.0, 1.0, "one"),
        line("LOCAL_B", 1.0, 2.0, "two"),
    ];
    link_speakers(&embedder, &mut roster, &mut spoken_lines, &samples).unwrap();
    assert_eq!(spoken_lines[0].speaker, "SPEAKER_00");
    assert_eq!(spoken_lines[1].speaker, "SPEAKER_01");
    assert_eq!(roster.len(), 2);
}

#[test]
fn a_short_turn_stays_unlinked() {
    let embedder = FixedEmbedder;
    let mut roster = SpeakerRoster::new();
    let samples = vec![0.0; 16_000];
    let mut spoken_lines = vec![line("SPEAKER_00", 0.0, 0.19, "nope")];
    link_speakers(&embedder, &mut roster, &mut spoken_lines, &samples).unwrap();
    assert_eq!(spoken_lines[0].speaker, "UNLINKED_00");
    assert!(roster.is_empty());
}

#[test]
fn a_turn_at_the_embed_floor_joins_the_roster() {
    let embedder = FixedEmbedder;
    let mut roster = SpeakerRoster::new();
    let samples = vec![0.0; 16_000];
    let mut spoken_lines = vec![line("SPEAKER_00", 0.0, 0.20, "yes")];
    link_speakers(&embedder, &mut roster, &mut spoken_lines, &samples).unwrap();
    assert_eq!(spoken_lines[0].speaker, "SPEAKER_00");
    assert_eq!(roster.len(), 1);
}
