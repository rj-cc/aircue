use ceremony::compositor::{audio_gains, compose, Frame, Transition};

fn pixel(frame: &Frame) -> [u8; 4] {
    [frame.rgba[0], frame.rgba[1], frame.rgba[2], frame.rgba[3]]
}

#[test]
fn cut_holds_outgoing_until_the_end() {
    let a = Frame::solid(2, 2, [255, 0, 0, 255]);
    let b = Frame::solid(2, 2, [0, 0, 255, 255]);
    assert_eq!(pixel(&compose(&a, &b, Transition::Cut, 0.4)), [255, 0, 0, 255]);
    assert_eq!(pixel(&compose(&a, &b, Transition::Cut, 1.0)), [0, 0, 255, 255]);
}

#[test]
fn crossfade_midpoint_is_average() {
    let a = Frame::solid(2, 2, [200, 0, 0, 255]);
    let b = Frame::solid(2, 2, [0, 0, 100, 255]);
    let mid = pixel(&compose(&a, &b, Transition::Crossfade, 0.5));
    assert_eq!(mid, [100, 0, 50, 255]);
}

#[test]
fn fade_black_passes_through_black() {
    let a = Frame::solid(2, 2, [255, 255, 255, 255]);
    let b = Frame::solid(2, 2, [0, 80, 200, 255]);
    assert_eq!(pixel(&compose(&a, &b, Transition::FadeBlack, 0.5)), [0, 0, 0, 255]);
    assert_eq!(pixel(&compose(&a, &b, Transition::FadeBlack, 1.0)), [0, 80, 200, 255]);
}

#[test]
fn audio_does_not_overlap_during_fade_to_black() {
    let (out_gain, in_gain) = audio_gains(Transition::FadeBlack, 0.5);
    assert_eq!(out_gain, 0.0);
    assert_eq!(in_gain, 0.0);
    let (out_gain, in_gain) = audio_gains(Transition::Crossfade, 0.25);
    assert!((out_gain - 0.75).abs() < 0.001);
    assert!((in_gain - 0.25).abs() < 0.001);
}


#[test]
fn active_transition_advances_and_waits_for_incoming_frame() {
    use ceremony::compositor::ActiveTransition;
    let mut tr = ActiveTransition::new(Transition::Crossfade, 1.0, true);
    assert!(tr.is_waiting());
    assert_eq!(tr.advance(0.1), 0.0);
    tr.mark_incoming_ready();
    assert!(!tr.is_waiting());
    assert!((tr.advance(0.5) - 0.5).abs() < 0.01);
    let (out_g, in_g) = tr.audio_gains();
    assert!((out_g - 0.5).abs() < 0.01);
    assert!((in_g - 0.5).abs() < 0.01);
    assert!(!tr.is_done());
    assert!((tr.advance(0.6) - 1.0).abs() < 0.01);
    assert!(tr.is_done());
}

#[test]
fn active_transition_fade_black_never_overlaps_audio() {
    use ceremony::compositor::ActiveTransition;
    let mut tr = ActiveTransition::new(Transition::FadeBlack, 1.0, false);
    for _ in 0..20 {
        tr.advance(0.05);
        let (out_g, in_g) = tr.audio_gains();
        assert!(
            out_g <= 0.001 || in_g <= 0.001,
            "fade-to-black audio overlapped: out={out_g}, in={in_g}"
        );
    }
    assert!(tr.is_done());
}
