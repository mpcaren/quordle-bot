use crate::{editor::Editor, engine::*, precision::trials};

#[test]
fn marks_repeated_letters_after_reserving_exact_matches() {
    assert_eq!(
        tiles(feedback(word("ALLEY"), word("APPLE"))),
        [2, 1, 0, 1, 0]
    );
    assert_eq!(
        tiles(feedback(word("EERIE"), word("SERVE"))),
        [0, 2, 2, 0, 2]
    );
    assert_eq!(tiles(feedback(word("BLOOM"), word("BLOOM"))), [2; 5]);
    assert_eq!(
        tiles(feedback(word("SHEEP"), word("PEEPS"))),
        [1, 0, 2, 1, 1]
    );
}

#[test]
fn editor_pastes_in_sections_and_accepts_partial_games() {
    let mut e = Editor::default();
    e.paste("Stare, pound\r\nflint");
    e.select(9);
    e.paste("grape light bloom chair");
    let mut p = Puzzle::sample();
    p.guesses.truncate(3);
    assert_eq!(e.puzzle(), Some(p));
    e.select(12);
    e.paste("other extra");
    assert!(!e.error.is_empty());
    assert_eq!(e.fields[12], "CHAIR");
}

#[test]
fn typing_advances_and_replaces_selected_words() {
    let mut e = Editor::default();
    for c in "starePOUND".chars() {
        e.letter(c);
    }
    assert_eq!(&e.fields[..2], ["STARE", "POUND"]);
    e.select(0);
    for c in "CRANE".chars() {
        e.letter(c);
    }
    assert_eq!(&e.fields[..2], ["CRANE", "POUND"]);
    e.backspace();
    assert_eq!(e.fields[0], "CRAN");
}

#[test]
fn rejects_gaps_duplicates_and_play_after_win() {
    let mut e = Editor::from_puzzle(&Puzzle::sample());
    e.fields[3].clear();
    assert!(e.puzzle().is_none());
    assert_eq!(e.active, 3);
    e.fields[3] = "LIGHT".into();
    e.fields[10] = "CHAIR".into();
    assert!(e.puzzle().is_none());
    e.fields[10] = "LIGHT".into();
    e.fields[7] = "EXTRA".into();
    assert!(e.puzzle().is_none());
    assert_eq!(e.active, 7);
}

#[test]
fn precision_is_monotonic_and_not_preset_only() {
    assert_eq!([0., 0.5, 1.].map(trials), [64, 2048, 65536]);
    let levels: Vec<_> = (0..=500).map(|i| trials(i as f32 / 500.)).collect();
    assert!(levels.windows(2).all(|w| w[1] > w[0]));
}

#[test]
fn solved_boards_retire_and_candidate_counts_agree() {
    let r = analyze(Puzzle::sample(), 128);
    assert_eq!(r.solved(), 4);
    for t in &r.turns {
        assert!(t.picks.windows(2).all(|p| p[0].turns <= p[1].turns));
        assert!(
            t.picks
                .iter()
                .all(|p| p.turns >= t.before.iter().filter(|p| !p.is_empty()).count() as f64)
        );
    }
    for pair in r.turns.windows(2) {
        assert!(pair[0].info <= pair[1].info);
        for i in 0..4 {
            let candidates = &pair[1].before[i];
            assert_eq!(pair[0].play.left[i], candidates.len());
            assert!(candidates.is_empty() || candidates.contains(&r.puzzle.answers[i]));
        }
    }
    let last = r.turns.last().unwrap();
    assert_eq!(last.play.left, [0; 4]);
    assert!(last.exhaustive);
    assert_eq!(last.play.turns, 1.5);
    assert_eq!(last.play.stats.hit, 0.5);
    assert_eq!(last.play.stats.bits, 1.);
    assert_eq!(last.info, 1.);
    assert!(!r.summary().contains("GRAPE"));
}

#[test]
fn nine_guesses_can_be_a_loss_and_repeated_guesses_give_no_clues() {
    let r = analyze(
        Puzzle {
            answers: Puzzle::sample().answers,
            guesses: vec![word("STARE"); 9],
        },
        64,
    );
    assert_eq!(r.solved(), 0);
    assert_eq!(r.turns[1].play.stats.bits, 0.);
    assert_eq!(r.turns[1].luck, None);
    assert_eq!(r.turns[8].play.left, r.turns[0].play.left);
    assert!(r.turns[1].play.skill < 70);
}

#[test]
fn missing_words_are_accepted_and_shared_feedback_is_consistent() {
    let mut p = Puzzle::sample();
    p.answers[0] = word("ZESTS");
    p.guesses = vec![word("ZESTS"), word("ARISE")];
    let r = analyze(p, 64);
    assert_eq!(r.extra_words, [word("ZESTS")]);
    assert_eq!(r.solved(), 1);
    assert_eq!(r.turns[1].before[0].len(), 0);
}

#[test]
fn rankings_do_not_leak_actual_feedback() {
    let mut p = Puzzle::sample();
    p.guesses.truncate(1);
    let a = analyze(p.clone(), 97);
    p.answers = ["CRANE", "BLUSH", "TIGER", "SPICE"].map(word);
    let b = analyze(p, 97);
    assert_eq!(a.turns[0].picks[0].word, b.turns[0].picks[0].word);
    assert_eq!(a.turns[0].play.turns, b.turns[0].play.turns);
    assert_ne!(a.turns[0].play.left, b.turns[0].play.left);
    assert_eq!(a.skill(), None);
    assert_eq!(a.turns[0].trials, 97);
}
