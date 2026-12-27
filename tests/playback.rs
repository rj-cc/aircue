use std::path::PathBuf;
use std::time::Duration;

use ceremony::playback::{wait_until, PlaybackState, VideoPlayer};

fn sample() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.mp4")
}

#[test]
fn loads_local_video_and_reports_duration() {
    let mut player = VideoPlayer::new().expect("libmpv");
    player.load(&sample()).expect("load");
    let ready = wait_until(&mut player, Duration::from_secs(5), |p| p.duration() > 1.0);
    assert!(ready, "duration was {}", player.duration());
    assert!((player.duration() - 2.0).abs() < 0.4, "duration {}", player.duration());
    assert_eq!(player.state(), PlaybackState::Playing);
}

#[test]
fn pause_seek_volume_and_stop_work() {
    let mut player = VideoPlayer::new().expect("libmpv");
    player.load(&sample()).expect("load");
    assert!(wait_until(&mut player, Duration::from_secs(5), |p| p.duration() > 1.0));

    player.pause().expect("pause");
    assert_eq!(player.state(), PlaybackState::Paused);
    std::thread::sleep(Duration::from_millis(200));
    let paused_at = player.position();
    std::thread::sleep(Duration::from_millis(300));
    let still = player.position();
    assert!((still - paused_at).abs() < 0.15, "paused position moved from {paused_at} to {still}");

    player.seek(1.0).expect("seek");
    let sought = wait_until(&mut player, Duration::from_secs(3), |p| (p.position() - 1.0).abs() < 0.35);
    assert!(sought, "seek landed at {}", player.position());

    player.set_volume(35.0).expect("volume");
    assert!((player.volume() - 35.0).abs() < 0.01);

    player.play().expect("play");
    assert_eq!(player.state(), PlaybackState::Playing);

    player.stop().expect("stop");
    assert_eq!(player.state(), PlaybackState::Stopped);
}

#[test]
fn detects_end_of_video() {
    let mut player = VideoPlayer::new().expect("libmpv");
    player.load(&sample()).expect("load");
    let ended = wait_until(&mut player, Duration::from_secs(8), |p| {
        p.state() == PlaybackState::Ended
    });
    assert!(ended, "state {:?}, error {:?}", player.state(), player.last_error());
    assert!(player.take_ended());
}

#[test]
fn renders_a_non_black_frame() {
    let mut player = VideoPlayer::new().expect("libmpv");
    player.load(&sample()).expect("load");
    assert!(wait_until(&mut player, Duration::from_secs(5), |p| p.duration() > 1.0));
    std::thread::sleep(Duration::from_millis(250));
    player.poll();
    let frame = player.render_frame(320, 240).expect("render");
    assert_eq!(frame.rgba.len(), 320 * 240 * 4);
    let bright = frame.rgba.chunks(4).filter(|px| px[0] as u16 + px[1] as u16 + px[2] as u16 > 40).count();
    assert!(bright > 1000, "expected visible pixels, got {bright}");
}

#[test]
fn missing_file_is_an_error() {
    let mut player = VideoPlayer::new().expect("libmpv");
    let err = player.load(PathBuf::from("/tmp/ceremony-missing-video.mp4").as_path()).unwrap_err();
    assert!(err.contains("not found"), "{err}");
}


#[test]
fn dual_deck_overlapping_video_playback_works() {
    let mut deck_a = VideoPlayer::new().expect("deck A libmpv");
    let mut deck_b = VideoPlayer::new().expect("deck B libmpv");
    let sample = sample();

    deck_a.load(&sample).expect("load A");
    deck_b.load(&sample).expect("load B");
    deck_a.set_volume(60.0).expect("vol A");
    deck_b.set_volume(40.0).expect("vol B");

    // Wait briefly until both decks decode a frame
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        deck_a.poll();
        deck_b.poll();
        if deck_a.has_video_frame() && deck_b.has_video_frame() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }

    let fa = deck_a.render_frame(160, 90).expect("render A");
    let fb = deck_b.render_frame(160, 90).expect("render B");
    assert_eq!(fa.rgba.len(), 160 * 90 * 4);
    assert_eq!(fb.rgba.len(), 160 * 90 * 4);
    assert!((deck_a.volume() - 60.0).abs() < 0.1);
    assert!((deck_b.volume() - 40.0).abs() < 0.1);

    // Blend the two live video frames with the compositor
    let blended = ceremony::compositor::compose(
        &ceremony::compositor::Frame { width: fa.width, height: fa.height, rgba: fa.rgba },
        &ceremony::compositor::Frame { width: fb.width, height: fb.height, rgba: fb.rgba },
        ceremony::compositor::Transition::Crossfade,
        0.5,
    );
    assert_eq!(blended.rgba.len(), 160 * 90 * 4);
    let _ = deck_a.stop();
    let _ = deck_b.stop();
}
