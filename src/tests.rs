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

#[test]
fn browser_game_survives_clipboard_and_native_framing() {
    use crate::bridge::*;
    let message = serde_json::json!({"type":"import","game":{
        "guesses":["stare","POUND","FLINT","LIGHT","GRAPE","CHAIR","BLOOM"],
        "answers":["GRAPE","LIGHT","BLOOM","CHAIR"]
    }});
    let mut frame = Vec::new();
    write_message(&mut frame, &message).unwrap();
    assert_eq!(read_message(&mut &frame[..]).unwrap(), message);
    assert!(read_message(&mut &frame[..frame.len() - 1]).is_err());
    assert!(read_message(&mut &u32::MAX.to_ne_bytes()[..]).is_err());
    let game = parse(&message.to_string()).unwrap().unwrap();
    assert_eq!(
        parse(&game.text().replace('\n', "\r\n")).unwrap().unwrap(),
        game
    );
    assert_eq!(
        Editor::from_words(&game.guesses, &game.answers).puzzle(),
        Some(Puzzle::sample())
    );
    assert!(parse("STARE POUND FLINT").is_none());
}

#[test]
fn browser_import_rejects_bad_data_without_truncation() {
    use crate::bridge::parse;
    for guesses in [
        "APPLE MANGO PEACH GRAPE EXTRA",
        "ONE",
        "APPLE2",
        "STARE STARE STARE STARE STARE STARE STARE STARE STARE STARE",
    ] {
        assert!(
            parse(&format!(
                "Guesses: {guesses}\nAnswers: APPLE MANGO PEACH GRAPE"
            ))
            .unwrap()
            .is_err()
        );
    }
    assert!(
        parse("Guesses: STARE\nAnswers: APPLE MANGO PEACH APPLE")
            .unwrap()
            .is_err()
    );
    assert!(
        parse(r#"{"guesses":["STARE",null],"answers":["APPLE","MANGO","PEACH","GRAPE"]}"#)
            .unwrap()
            .is_err()
    );
}

#[test]
fn windows_clipboard_round_trips_a_bitmap() {
    let mut bmp = std::io::Cursor::new(vec![]);
    let img = image::RgbImage::from_pixel(3, 2, image::Rgb([0, 138, 61]));
    img.write_to(&mut bmp, image::ImageFormat::Bmp).unwrap();
    let reconstructed = crate::bridge::dib_to_bmp(&bmp.into_inner()[14..]).unwrap();
    assert_eq!(
        image::load_from_memory(&reconstructed).unwrap().to_rgb8(),
        img
    );
    assert!(crate::bridge::dib_to_bmp(&[0; 8]).is_none());
}

#[test]
fn screenshot_review_prefers_blanks_and_clears_flags_as_edited() {
    let mut e = Editor::from_scan(crate::screenshot::Scan {
        guesses: vec!["SLATE".into()],
        answers: ["GRAPE", "", "CHAIR", "BLOOM"].map(str::to_owned),
        patterns: Default::default(),
        doubtful: vec![0, 10, 12],
    });
    assert_eq!(e.active, 10);
    assert!(e.puzzle().is_none());
    e.paste("light");
    assert!(!e.flags[10] && e.flags[12]);
    e.select(0);
    e.letter('s');
    assert!(!e.flags[0]);
    e.select(12);
    e.backspace();
    assert!(!e.flags.contains(&true));
}

#[test]
fn reads_underlined_results_without_guessing_the_play_history() {
    use image::{Rgb, RgbImage};
    let answers = Puzzle::sample().answers;
    let sheet = image::load_from_memory(include_bytes!("../assets/glyphs.png"))
        .unwrap()
        .into_luma8();
    let mut image = RgbImage::from_pixel(1220, 310, Rgb([255; 3]));
    for (board, answer) in answers.iter().enumerate() {
        let x = 66 + board as u32 % 2 * 760;
        let y = 20 + board as u32 / 2 * 136;
        for (i, &c) in answer.iter().enumerate() {
            let glyph = u32::from(c - b'A') * 72;
            for dy in 0..84 {
                for dx in 0..72 {
                    let gray = sheet.get_pixel(glyph + dx, dy)[0];
                    image.put_pixel(x + i as u32 * 72 + dx, y + dy, Rgb([255, gray, gray]));
                }
            }
        }
        for dx in 0..360 {
            image.put_pixel(x + dx, y + 84, Rgb([255, 0, 0]));
        }
    }
    let result = crate::screenshot::scan(&image).unwrap();
    assert!(result.guesses.is_empty());
    assert_eq!(result.answers, answers.map(name));
}

#[test]
fn pairs_result_words_with_unsolved_boards_without_overwriting_conflicting_games() {
    use crate::screenshot::Scan;
    let puzzle = Puzzle::sample();
    let guesses = vec![word("STARE"); 9];
    let board = Scan {
        guesses: guesses.iter().copied().map(name).collect(),
        answers: Default::default(),
        patterns: puzzle
            .answers
            .map(|a| guesses.iter().map(|&g| feedback(g, a)).collect()),
        doubtful: vec![9, 10, 11, 12],
    };
    let panel = Scan {
        guesses: vec![],
        answers: puzzle.answers.map(name),
        patterns: Default::default(),
        doubtful: vec![9, 10, 11, 12],
    };
    let mut editor = Editor::from_scan(board.clone());
    let mut different = panel.clone();
    different.answers[2] = "STARE".into();
    let before = editor.fields.clone();
    assert!(editor.add_scan(different).is_err());
    assert_eq!(editor.fields, before);
    assert!(board.clone().pair(board).is_err());
    editor.add_scan(panel).unwrap();
    assert_eq!(
        editor.puzzle().unwrap(),
        Puzzle {
            guesses,
            answers: puzzle.answers
        }
    );
    assert!(!editor.flags.contains(&true));
}

#[test]
fn reads_four_boards_from_encoded_pixels_and_rejects_blank_tiles() {
    use image::{ImageFormat, Rgb, RgbImage};
    let p = Puzzle::sample();
    let sheet = image::load_from_memory(include_bytes!("../assets/glyphs.png"))
        .unwrap()
        .into_luma8();
    let mut img = RgbImage::from_pixel(864, 1440, Rgb([20, 21, 23]));
    for (board, answer) in p.answers.into_iter().enumerate() {
        for (r, &guess) in p.guesses.iter().enumerate() {
            for (c, kind) in tiles(feedback(guess, answer)).into_iter().enumerate() {
                let left = (board as u32 % 2) * 448 + c as u32 * 80;
                let top = (board as u32 / 2) * 760 + r as u32 * 92;
                let bg = [[228u8, 228, 231], [250, 204, 21], [52, 211, 153]][kind as usize];
                let glyph = (guess[c] - b'A') as u32 * 72;
                for y in 0..84 {
                    for x in 0..72 {
                        let ink = sheet.get_pixel(glyph + x, y)[0] as u16;
                        img.put_pixel(
                            left + x,
                            top + y,
                            Rgb(bg.map(|v| (v as u16 * ink / 255) as u8)),
                        );
                    }
                }
            }
            if guess == answer {
                break;
            }
        }
    }
    let mut png = std::io::Cursor::new(vec![]);
    img.write_to(&mut png, ImageFormat::Png).unwrap();
    let scan = crate::screenshot::scan_bytes(png.get_ref()).unwrap();
    assert_eq!(Editor::from_scan(scan).puzzle(), Some(p));
    for y in 0..84 {
        for x in 0..72 {
            img.put_pixel(x, y, Rgb([228, 228, 231]));
        }
    }
    assert!(crate::screenshot::scan(&img).is_err());
    assert!(crate::screenshot::scan_bytes(b"Quordle share text").is_err());
}

/// Local check against paired boards_*.png and game_*.json practice captures.
#[test]
#[ignore]
fn real_screenshots() {
    use image::{DynamicImage, imageops::FilterType};
    let dir = std::env::var("QB_SHOTS").unwrap();
    let mut count = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        let f = p.file_name().unwrap().to_string_lossy().to_string();
        if !f.starts_with("boards_") || !f.ends_with(".png") {
            continue;
        }
        let img = image::open(&p).unwrap().to_rgb8();
        let base = crate::screenshot::scan(&img).unwrap();
        let expected = std::fs::read_to_string(
            p.with_file_name(f.replace("boards_", "game_"))
                .with_extension("json"),
        )
        .unwrap();
        let game = crate::bridge::parse(&expected).unwrap().unwrap();
        assert_eq!(base.guesses, game.guesses, "{f}");
        assert_eq!(base.answers.as_slice(), game.answers, "{f}");
        let panel = p.with_file_name(f.replace("boards_", "shot_"));
        if panel.exists() {
            let results = crate::screenshot::scan_bytes(&std::fs::read(panel).unwrap()).unwrap();
            assert_eq!(results.answers.as_slice(), game.answers, "{f} results");
            assert!(results.guesses.is_empty());
            let mut review = Editor::from_scan(results.clone());
            review.add_scan(base.clone()).unwrap();
            assert_eq!(&review.fields[9..], game.answers);
            assert_eq!(base.clone().pair(results).unwrap().answers, base.answers);
        }
        count += 1;
        let mut variants: Vec<(String, image::RgbImage)> = vec![];
        for scale in [0.75f32, 0.55, 0.42] {
            let (w, h) = (
                (img.width() as f32 * scale) as u32,
                (img.height() as f32 * scale) as u32,
            );
            variants.push((
                format!("scale {scale}"),
                image::imageops::resize(&img, w, h, FilterType::Triangle),
            ));
        }
        for q in [80u8, 45] {
            let mut buf = std::io::Cursor::new(vec![]);
            DynamicImage::ImageRgb8(img.clone())
                .write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(
                    &mut buf, q,
                ))
                .unwrap();
            variants.push((
                format!("jpeg {q}"),
                image::load_from_memory(buf.get_ref()).unwrap().to_rgb8(),
            ));
        }
        // Roughly what a Display P3 capture does to sRGB colors.
        let mut p3 = img.clone();
        p3.pixels_mut().for_each(|p| {
            let [r, g, b] = p.0.map(|v| v as f32);
            p.0 = [
                (0.82 * r + 0.18 * g) as u8,
                (0.03 * r + 0.96 * g + 0.01 * b) as u8,
                (0.02 * r + 0.07 * g + 0.91 * b) as u8,
            ];
        });
        variants.push(("p3".into(), p3));
        for (name, v) in variants {
            let s = crate::screenshot::scan(&v).unwrap();
            assert_eq!(s.guesses, game.guesses, "{f} {name}");
            assert_eq!(s.answers.as_slice(), game.answers, "{f} {name}");
        }
        println!("{f}: {:?}", base);
    }
    assert!(count > 0);
}
