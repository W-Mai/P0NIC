//! A separate page, so accepting a practice fight never steals the
//! ordinary restart, hotfix or return-to-title gestures.
use super::*;
use mirui::ui::HitTarget;

fn zh(g: &GameHandle) -> bool {
    g.lang() == crate::i18n::Lang::Zh
}
fn h() -> i32 {
    (safe_area::current().content_height() - 12).clamp(1, if w() < 380 { 324 } else { 248 })
}
fn w() -> i32 {
    (safe_area::current().content_width() - 12).clamp(1, 592)
}
fn available(g: &GameHandle) -> bool {
    g.screen() == Screen::Results && g.read(Game::has_review)
}
fn hint(g: &GameHandle) -> String {
    let base = if compact() && g.shift().is_none() {
        if safe_area::current().content_width() < 420 {
            Phrase::new("Win · OT", "打卡加班")
        } else {
            Phrase::new("Win · OT", "打卡 · 加班")
        }
    } else if g.shift().is_some() {
        Phrase::new("OT rank", "加班榜")
    } else {
        Phrase::new("Overtime", "自愿加班")
    };
    match g.input_mode() {
        InputMode::Touch => format!("{} >", base.get()),
        InputMode::Gamepad => format!("{} [Y]", base.get()),
        _ => format!("{} [T]", base.get()),
    }
}

#[compose]
pub(super) fn receipt(game: model!(Game), small: bool) -> Entity {
    ui! {
        Row (width:${if small{Dimension::px(if safe_area::current().content_width()<420 {76}else{110})}else{Dimension::FULL}},
            height:${if small{Dimension::FULL}else{Dimension::px(line_box(theme::TEXT_HEADLINE))}},
            gap:4,align:AlignItems::Center,justify:JustifyContent::Center) {
            Text (visible:${!small||!available(&game)}, style:TITLE,
                font_size:${FontSize::pixels(if small{if safe_area::current().content_width()<420 {16}else{20}}else{theme::TEXT_HEADLINE})},
                text_color:${outcome(&game).1},text:${outcome(&game).0})
            View (visible:${available(&game)},width:${if small{Dimension::FULL}else{Dimension::px(148)}},min_width:0,
                padding:Padding::hv_px(4,0),height:Dimension::FULL,align:AlignItems::Center,justify:JustifyContent::Center)
            [Surface{skin:Skin::Card,accent:theme::COIN},InteractionFeedback]
            on Tap {game.update(Game::open_review);} {
                Text(style:CAPTION,text_color:theme::COIN,text:${hint(&game)},capacity:72)
            }
        }
    }
}

fn record(g: &GameHandle) -> String {
    let scores = g.read(|s| s.sim.meta.overtime);
    let mut board = String::new();
    for (i, score) in scores.into_iter().enumerate() {
        if i != 0 {
            board.push_str("   ");
        }
        board.push_str(&format!(
            "#{}  {}",
            i + 1,
            if score == 0 {
                "-".into()
            } else {
                score.to_string()
            }
        ));
    }
    board
}
fn status(g: &GameHandle) -> String {
    if let Some(s) = g.shift() {
        let result = if !s.survived {
            Phrase::new("No score posted", "未计入加班榜")
        } else if !s.saved {
            Phrase::new("Save pending", "等待存档写入")
        } else if s.posted {
            Phrase::new("On the board", "已上榜")
        } else {
            Phrase::new("Shift completed", "加班完成")
        };
        return if zh(g) {
            format!("加班击杀 {}   ·   {}", s.kills, result.get())
        } else {
            format!("{} kills   ·   {}", s.kills, result.get())
        };
    }
    let left = g.read(|s| (s.sim.wave_len - s.sim.wave_time).ceil().to_int().max(0));
    if zh(g) {
        format!("暴君已倒下   ·   提前 {left} 秒打卡")
    } else {
        format!("Tyrant down   ·   Clocked out {left}s early")
    }
}
fn can_start(g: &GameHandle) -> bool {
    g.shift().is_none() && available(g)
}

#[compose]
pub(super) fn review(game: model!(Game)) -> Entity {
    ui! {
        View (visible:${game.review_open() && game.screen()==Screen::Results},position:Position::Absolute,
            top:${safe_area::current().top},left:${safe_area::current().left},width:${safe_area::current().width()},
            height:${safe_area::current().height()},align:AlignItems::Center,justify:JustifyContent::Center)
        [HitTarget]{
            Column(width:${Dimension::px(w())},height:${Dimension::px(h())},
                padding:Padding::px(10),gap:6,align:AlignItems::Stretch)
            [Surface{skin:Skin::Panel,accent:theme::METER_SHIELD}]{
                Text(style:LABEL,font_size:theme::TEXT_BODY,text_color:theme::COIN,text:${status(&game)},capacity:160)
                Scroll(width:Dimension::FULL,grow:1,min_height:0,clip_children:true) {
                    Column(width:Dimension::FULL,shrink:0,height:Dimension::Content,align:AlignItems::Stretch,gap:8){
                        Text(style:LABEL,text_color:ColorToken::Success,
                            text:${Phrase::new("Victory and rewards are safe","通关与奖励已保留")})
                        Text(style:CAPTION,text:${Phrase::new("One 30s shift with your current build and HP. Only kills from a completed shift count. Exiting or dying forfeits this score.","保留当前装备与生命，再战 30 秒。每局可加班一次，撑到结束才计击杀。中途离开或倒下只放弃本次加班成绩。")})
                        Text(style:LABEL,text_color:theme::METER_SHIELD,
                            text:${Phrase::new("Overtime   /   Local best kills","加班榜   /   本机击杀前五")})
                        Text(style:LABEL,text_color:theme::COIN,text:${record(&game)},capacity:160)
                    }
                }
                Row(height:${Dimension::px(if h()<300{32}else{40})},shrink:0,gap:6,align:AlignItems::Stretch){
                    View(grow:1,min_width:0,align:AlignItems::Center,justify:JustifyContent::Center)
                    [Surface{skin:Skin::Quiet,accent:theme::METER_SHIELD},InteractionFeedback]
                    on Tap{game.update(Game::close_review);}{
                        Text(style:LABEL,text:${Phrase::new("Results","返回结算")})
                    }
                    View(grow:1,min_width:0,visible:${can_start(&game)},align:AlignItems::Center,justify:JustifyContent::Center)
                    [Surface{skin:Skin::Card,accent:theme::COIN},InteractionFeedback]
                    on Tap{game.update(Game::start_exercise);}{
                        Text(style:LABEL,text_color:theme::COIN,text:${Phrase::new("Start 30s","加班 30 秒")})
                    }
                }
            }
        }
    }
}
