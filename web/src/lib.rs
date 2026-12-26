//! An NES for the play page: a thin C interface over tetanes-core, one console at a time.

use std::cell::RefCell;
use tetanes_core::{
    control_deck::{Config, ControlDeck},
    input::{JoypadBtnState, Player},
    prelude::RamState,
    video::VideoFilter,
};

thread_local! {
    static DECK: RefCell<Option<ControlDeck>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut ControlDeck) -> T) -> T {
    DECK.with_borrow_mut(|d| f(d.as_mut().expect("load comes first")))
}

/// Room for the page to copy a ROM into.
#[no_mangle]
pub extern "C" fn room(len: usize) -> *mut u8 {
    Box::leak(vec![0u8; len].into_boxed_slice()).as_mut_ptr()
}

/// # Safety
/// `rom` and `len` are what `room` returned and was given.
#[no_mangle]
pub unsafe extern "C" fn load(rom: *mut u8, len: usize, sample_rate: f32) -> bool {
    let rom = Box::from_raw(std::ptr::slice_from_raw_parts_mut(rom, len));
    let config = Config::default()
        .with_ram_state(RamState::AllZeros)
        .with_filter(VideoFilter::Pixellate)
        .with_sram_dir(None);
    let mut deck = ControlDeck::with_config(config);
    let ok = deck.load_rom("bunny blast", &mut &rom[..]).is_ok();
    deck.set_sample_rate(sample_rate);
    DECK.set(Some(deck));
    ok
}

/// Runs one video frame with these buttons held (A, B, Select, Start, up, down, left, right from bit 0).
#[no_mangle]
pub extern "C" fn frame(buttons: u16) -> *const u8 {
    with(|d| {
        d.joypad_mut(Player::One).buttons = JoypadBtnState::from_bits_truncate(buttons);
        let _ = d.clock_frame();
        d.frame_buffer().as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn sound() -> *const f32 {
    with(|d| d.audio_samples().as_ptr())
}

#[no_mangle]
pub extern "C" fn sound_len() -> usize {
    with(|d| d.audio_samples().len())
}

/// Nothing here needs real randomness, and the page has no way to give it any.
#[no_mangle]
unsafe extern "Rust" fn __getrandom_v03_custom(
    dest: *mut u8,
    len: usize,
) -> Result<(), getrandom::Error> {
    std::ptr::write_bytes(dest, 0, len);
    Ok(())
}
