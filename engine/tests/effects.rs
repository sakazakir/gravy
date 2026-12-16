//! 今ターンの効果の宣言表（src/effects.rs）のテスト: 表から作った定数・名前・元のカード・観測の区間が、
//! 表にする前（origin/main 6d9cf67）と同じであること。値は変更前のエンジンで測って固定した。

use gravy_engine::cards::{effect_card, effect_name};
use gravy_engine::obs::{obs_layout, OBS_DIM};

/// FNV-1a（64 ビット）。
fn fnv(h: &mut u64, b: &[u8]) {
    for &x in b {
        *h ^= x as u64;
        *h = h.wrapping_mul(0x100000001b3);
    }
}

/// 観測の区間（名前・長さ・最大値）の並びのハッシュ。
fn layout_hash() -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for (name, len, max) in obs_layout() {
        fnv(&mut h, name.as_bytes());
        fnv(&mut h, &[0]);
        fnv(&mut h, &(len as u64).to_le_bytes());
        fnv(&mut h, &[max]);
    }
    h
}

/// 全 ID（0..=255）の effect_name・effect_card のハッシュ。
fn effect_table_hash() -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for id in 0..=255u8 {
        fnv(&mut h, &[id]);
        fnv(&mut h, effect_name(id).as_bytes());
        fnv(&mut h, &effect_card(id).to_be_bytes()); // u8 の頃の [0, カード] と同じバイト列
    }
    h
}

#[test]
fn obs_and_effect_tables_unchanged() {
    let (l, e) = (layout_hash(), effect_table_hash());
    println!("OBS_DIM {OBS_DIM} layout {l:#x} effects {e:#x}");
    assert_eq!(OBS_DIM, OBS_DIM_BEFORE, "OBS_DIM が変わった");
    assert_eq!(l, LAYOUT_BEFORE, "obs_layout の名前・長さ・並びが変わった");
    assert_eq!(e, EFFECTS_BEFORE, "effect_name・effect_card が変わった");
}

// v3（Viserai の土台）: カードの表が 198 種に（NC）、末尾に v3. の区間（Runechant の数・誘発、変身、Gate・失ったライフの数、秘術ダメージ）。
// v2 の値は OBS_DIM 5808・layout 0x74a250b7390044d6（効果の表は変わらない）
// v3 K5: 効果 2 つ（consuming_strength・snapdragon_scalers）を k1. の区間に（席ごと = +4）。土台の値は 9198・0xb511ba187b6ed45b・0xf809c538ccc1e4d8
const OBS_DIM_BEFORE: usize = 9202;
const LAYOUT_BEFORE: u64 = 0x6fded3fbc577d33b;
const EFFECTS_BEFORE: u64 = 0xce78a3d2c44f77f7;
