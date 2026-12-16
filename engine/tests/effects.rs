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
// v2 の値は OBS_DIM 5808・layout 0x74a250b7390044d6。v3 の土台だけのときは 9198・0xb511ba187b6ed45b・効果 0xf809c538ccc1e4d8。
// v3 のカード（担当 A〜E）: 効果を区間 G（B 11 種・C 5 種・D 4 種）と k1.（E 2 種）に足して 9198 → 9242
// 2 回目の担当 G: フェイズの one-hot を 25 → 33（CHOOSEBOTTOM 31・MULTICHOOSETHEIRDISCARD 32）、区間 G に eff.succumb で 9242 → 9260
const OBS_DIM_BEFORE: usize = 9260;
const LAYOUT_BEFORE: u64 = 0xc31f27675eb4c250;
const EFFECTS_BEFORE: u64 = 0xf9204183b94fe5c1;
