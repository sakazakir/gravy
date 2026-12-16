//! v3 担当 O のカードのテスト（cards/viserai_o.rs）。根拠は Talishar（b34ad12b）の ファイル:行。
//! 局面: p1 = Viserai が先手で M、p2 = Levia（装備なし）。

use gravy_engine::cards::levia_k2;
use gravy_engine::cards::viserai_o::*;
use gravy_engine::cards_gen::*;
use gravy_engine::config::SideConfig;
use gravy_engine::game::*;
use gravy_engine::types::*;
use gravy_engine::{Config, Game};

const FILL: CardId = GRAVELING_GROWL_RED;
const VFILL: CardId = DREAD_SCREAMER_RED;

fn setup(hand: &[CardId], runechants: usize) -> Game {
    let v = SideConfig {
        hero: VISERAI_THE_FORSAKEN,
        weapons: vec![REAPING_BLADE],
        hand: hand.to_vec(),
        auras: vec![RUNECHANT; runechants],
        deck: vec![VFILL; 20],
        ..Default::default()
    };
    let l = SideConfig { hero: LEVIA_SHADOWBORN_ABOMINATION, weapons: vec![HEXAGORE_THE_DEATH_HYDRA], deck: vec![FILL; 20], ..Default::default() };
    Game::new(&Config { p: [v, l], first: 0, turn: 1 }, 7)
}

fn legal(g: &Game) -> Vec<Action> {
    let mut l = ActionList::default();
    g.legal(&mut l);
    l.as_slice().to_vec()
}

fn effect(g: &Game, id: u8) -> Option<Effect> {
    g.eff[..g.n_eff as usize].iter().copied().find(|e| e.id == id)
}

/// Painful Passage を出して、手札の target を追放し、ボタン btn を選ぶ（SUPCards.php:2781-2791）。
fn play_pp(g: &mut Game, target: CardId, btn: u8) {
    g.step(Action::with_card(A_HAND, PAINFUL_PASSAGE_RED));
    for _ in 0..10 {
        if g.phase == PH_MAYCHOOSEMZ {
            break;
        }
        g.step(Action::PASS);
    }
    assert_eq!(g.phase, PH_MAYCHOOSEMZ, "手札の攻撃アクションを選ぶ（MAYCHOOSEMULTIZONE）");
    // 攻撃アクションだけが選択肢（MYHAND:type=AA）
    for o in &g.opts[..g.n_opts as usize] {
        assert_eq!(ci(g.p[0].hand.c[o.idx() as usize]).ty, TY_ATTACK);
    }
    g.step(Action::choose(Z_MYHAND, target));
    assert_eq!(g.phase, PH_BUTTON, "buff / go_again");
    assert_eq!(g.p[0].banish.c[g.p[0].banish.len() - 1], target, "追放した");
    g.step(Action::new(A_BUTTON, btn));
}

/// 効果は追放したカードの位置（uid）に結び付く。Rune Gate で追放から出して攻撃するとその攻撃 +3（EffectPowerModifier、
/// IsCombatEffectLimited CardLogic.php:268-289）。リンクの終わりに消える（CleanUpCombatEffects）。
#[test]
fn buff_applies_when_played_from_banish() {
    let mut g = setup(&[PAINFUL_PASSAGE_RED, VANTOM_WRAITH_RED, VFILL], 3);
    assert!(g.feat & FT_VISERAI_O != 0);
    play_pp(&mut g, VANTOM_WRAITH_RED, BTN_BUFF);
    let e = effect(&g, E_PP_BUFF).expect("効果");
    assert_eq!(e.uid as usize, g.p[0].banish.len() - 1);
    assert_eq!(levia_k2::banish_class(&g, 0, e.uid as usize) >> 27, 1, "LegalBanishClass の pp");
    // 解決を終えて M へ
    for _ in 0..10 {
        if g.phase == PH_M && g.n_layers == 0 {
            break;
        }
        g.step(Action::PASS);
    }
    let a = Action::choose(levia_k2::Z_MYBANISH, VANTOM_WRAITH_RED);
    assert!(legal(&g).contains(&a), "Rune Gate で追放から出せる");
    g.step(a);
    for _ in 0..20 {
        if g.n_chain > 0 {
            break;
        }
        let l = legal(&g);
        // 許可のボタン（Rune Gate）や支払いは最初の手
        let x = if l.contains(&Action::PASS) && g.phase != PH_BUTTON { Action::PASS } else { l[0] };
        g.step(x);
    }
    assert!(g.n_chain > 0);
    assert_eq!(g.chain[0].card, VANTOM_WRAITH_RED);
    assert_eq!(g.chain[0].pow_mod, 3, "+3");
    assert!(effect(&g, E_PP_BUFF).unwrap().active);
}

/// 手札に攻撃アクションが無ければ何も起きない（MULTIZONEINDICES が PASS → 後は subsequent で飛ぶ）。
#[test]
fn no_attack_in_hand_does_nothing() {
    let mut g = setup(&[PAINFUL_PASSAGE_RED, PAINFUL_PASSAGE_RED], 0);
    g.step(Action::with_card(A_HAND, PAINFUL_PASSAGE_RED));
    for _ in 0..10 {
        if g.phase == PH_M && g.n_layers == 0 {
            break;
        }
        assert_ne!(g.phase, PH_MAYCHOOSEMZ);
        g.step(Action::PASS);
    }
    assert!(effect(&g, E_PP_BUFF).is_none() && effect(&g, E_PP_GA).is_none());
    assert_eq!(g.p[0].banish.len(), 0);
}

/// 追放の前のカードが取り除かれたら位置を詰める。結び付いたカード自身がプレイ以外で離れたら、どれにも当たらない。
#[test]
fn uid_follows_banish_removal() {
    let mut g = setup(&[PAINFUL_PASSAGE_RED, VANTOM_WRAITH_RED, VFILL], 0);
    g.banish_card(CULL_RED, 0, F_HAND, BM_NONE, 0, 0);
    play_pp(&mut g, VANTOM_WRAITH_RED, BTN_GO_AGAIN);
    assert_eq!(effect(&g, E_PP_GA).unwrap().uid, 1);
    g.banish_remove(0, 0);
    assert_eq!(effect(&g, E_PP_GA).unwrap().uid, 0);
    g.banish_remove(0, 0);
    assert_eq!(effect(&g, E_PP_GA).unwrap().uid, UID_GONE);
}
