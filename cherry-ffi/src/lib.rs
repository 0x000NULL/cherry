//! Cherry's C ABI for the Fruit Basket mobile apps (prefix `fb_cherry_`). The surface is filled in
//! at M6 on CORE-ABI v1.3 (`..\ios\docs\CORE-ABI.md`; Fig's mapping in `..\fig\docs\ffi-v1.3.md`):
//! SMS 256x192 (224/240-line modes), GG 160x144 through the per-frame size, the pad's two buttons
//! plus Pause (mapped to Start) or the GG's Start. Anything that does not fit goes into
//! `docs/ffi-v1.4-draft.md`.
//! Never add frontend dependencies here: the crate must build for aarch64-apple-ios(-sim) and
//! aarch64-linux-android.

/// The CORE-ABI minor version Cherry implements.
pub const ABI_MINOR: u32 = 3;

/// The core's version string, for the apps' about screens.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The largest picture the core hands over: 256x240 RGBA.
pub const MAX_FRAME_BYTES: usize = 256 * 240 * 4;

#[cfg(test)]
mod tests {
    #[test]
    fn the_core_links() {
        let cart = cherry_core::cart::Cart::load(&[0u8; 0x8000], Some("gg")).unwrap();
        let mut sms = cherry_core::Sms::new(&cart, false);
        sms.run_frame();
        let (w, h) = sms.frame_size();
        assert_eq!((w, h), (160, 144));
        assert!(w * h * 4 <= super::MAX_FRAME_BYTES);
    }
}
