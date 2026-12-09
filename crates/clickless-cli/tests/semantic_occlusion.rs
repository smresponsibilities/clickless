#![cfg(all(windows, feature = "test-fixture-target"))]

#[test]
fn real_topmost_occlusion_styles_and_noactivate_overlay() {
    clickless_platform::windows::hint_probe::fixture_validation::occlusion_and_nonactivation()
        .expect("native occlusion matrix and no foreground steal");
}
