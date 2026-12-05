# potato_bro 设计契约

土豆兄弟式俯视角竞技场幸存者。单个 `install()` 驱动桌面 SDL 与 Web Canvas 两个入口。

本文件是各模块实现者之间的**契约**。签名与字段名以本文件为准；实现者可以增加字段和方法，
但不要改动已有公开签名——其它模块在并行开发时会按这些签名写代码。

## 1. 目录与所有权

```
Cargo.toml            根包 potato-bro（lib: rlib + cdylib）
.cargo/config.toml    SDL2 链接参数
examples/desktop.rs   桌面入口（SdlSurface + install + app.run()）
examples/snapshot.rs  无头快照：FramebufSurface 回调导出 PNG
src/lib.rs            install()、模块声明、跨模块装配（集成者维护）
src/web.rs            wasm 入口（WebCanvasSurface）
src/data/             静态内容表：纯 Rust，const/static，零堆
src/sim/              玩法模拟：纯 Rust，不依赖 mirui
src/i18n.rs           Lang 与界面文案
src/model.rs          #[model] 应用状态（界面观察它）
src/view/             自定义 #[view]：竞技场矢量地面、矢量特效、Sprite Stack 舞台
src/ui/               #[compose] 界面：标题、选角、选武器、HUD、升级、商店、暂停、结算
src/audio.rs          合成音效与音乐（AudioCue / Score）
src/save.rs           存档模型（#[persist]）
tests/                集成测试
docs/DESIGN.md        本文件
```

依赖：`mirui = { path = "../miru", features = ["std", "persistence", "audio"] }`、
`mirui-sprite-stack = { path = "../miru/extensions/sprite-stack" }`；wasm32 目标改用
`web-canvas` / `web-audio` 并加 `wasm-bindgen`、`web-sys`。

## 2. miruistic 守则（所有模块适用）

1. 界面树一律用 `ui!` DSL；根节点用 `app.spawn_root()`，子树用 `app.compose(root, ...)`。
   不手写 WidgetBuilder 链，不在 `ui!` 之外 `world.insert(Parent/Children/业务组件)`——额外组件走
   enchant 块 `[ ... ]`。
2. 文本用 `Text` widget；`Row` / `Column` 用 typed widget；网格用嵌套 `walk`；
   跨 `ui!` 引用实体用 `id: "xxx"` + `id("xxx")`。
3. Flex 布局负责定位；`Position::Absolute` 只留给 overlay。
4. 角色宏走 prelude 短写：`#[model]` `#[compose]` `#[view]` `#[system]` `#[event]` `#[animate]`，
   角色参数用 `model!()` `res!()` `query!()` `commands!()` `entity!()` `motion!()` `paint!()`
   `component!()` `event!()`。普通作者代码**不直接操作 World**。
5. 绘制坐标、尺寸、变换与模拟层数值一律用 `Fixed`（Q24.8）；`src/sim` 与 `src/data` 启用
   `#![deny(clippy::float_arithmetic)]`。表现层统一经 `crate::model::fixed()` 转换。
6. alloc 纪律：优先 `const`/`static`（`path!` 静态路径、`&'static [T]`）；其次栈上定长数组；
   每帧重建的缓冲放长生命周期容器里 `clear()` 复用；公开绘制数据用 `Cow<'static, [T]>`；
   不为变换结果每帧新分配路径。稳态帧应零分配。
7. 组件颜色字段用 `ThemedColor` / `ColorToken`，主题用 `Theme` + `StyleSheetPlugin` 的 class。
8. 改动 sim / 动画 / widget 逻辑必须配单元测试。
9. 外部文本（README、注释、文档）用名词性陈述：不写「灵感来自 X」、不写迭代叙事、
   不用 we / our / the project 当主语。
10. 字库是预烘焙 atlas，缺字显示空白。所有界面字符串用到的字符必须进字库，
    由 `tools/charset` 扫描源码字符串字面量生成字符集并由测试校验。

## 3. 模拟层契约（src/data、src/sim）

纯 Rust，只依赖 `mirui::types`（`Fixed` / `Fixed64`），不碰 ECS / UI / World。不使用 `unsafe`。
对任何输入（含 dt = 0、非有限值、越界索引）不 panic。

### 3.1 常量

```rust
pub const ARENA_W: Fixed = Fixed::from_int(1600);
pub const ARENA_H: Fixed = Fixed::from_int(1000);
pub const MAX_WEAPONS: usize = 6;
pub const MAX_ENEMIES: usize = 192;
pub const MAX_PROJECTILES: usize = 256;
pub const MAX_PICKUPS: usize = 256;
pub const MAX_HAZARDS: usize = 96;
pub const MAX_EVENTS: usize = 192;
pub const WAVE_COUNT: u32 = 20;
pub const FIXED_DT: Fixed = Fixed::from_ratio(1, 60);
```

### 3.2 数据表（src/data）

下面各节的骨架把数值字段写作 `f32` 只为示意语义，实际类型一律是 `Fixed`（Q24.8）。

所有 ID 是 `#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]` 的枚举，带
`pub const COUNT: usize`、`pub const ALL: [Self; COUNT]`，并提供 `pub fn def(self) -> &'static XDef`。
枚举判别值即数组下标。

```rust
/// 双语文案：(英文, 中文)
pub type Text = (&'static str, &'static str);

pub enum Stat { MaxHp, HpRegen, LifeSteal, Damage, MeleeDamage, RangedDamage,
                AttackSpeed, CritChance, Armor, Dodge, Speed, Luck, Harvest,
                Range, Explosion }            // 15 项
pub const STAT_COUNT: usize = 15;
pub struct StatMeta { pub id: Stat, pub name: Text, pub desc: Text,
                      pub percent: bool, pub base: i32, pub min: i32, pub max: i32 }

pub enum CharacterId { /* 10 个 */ }
pub struct CharacterDef {
    pub id: CharacterId, pub name: Text, pub desc: Text,
    pub stats: [i32; STAT_COUNT],              // 初始属性
    pub start_weapons: &'static [WeaponId],    // 开局可选武器池
    pub trait_id: Trait,
    pub unlock: Unlock,                        // Always | ReachWave(u32) | TotalKills(u32)
    pub look: CharacterLook,                   // 外观：配色 / 帽子 / 配饰，表现层据此建体素模型
}

pub enum WeaponId { /* 24 个：12 近战 + 12 远程 */ }
pub enum WeaponKind { Melee, Ranged }
pub enum WeaponTag { Blade, Blunt, Pierce, Gun, Bow, Arcane, Fire, Ice, Lightning, Explosive }
pub struct WeaponDef {
    pub id: WeaponId, pub name: Text, pub desc: Text,
    pub kind: WeaponKind, pub tags: &'static [WeaponTag],
    pub damage: [f32; 4],          // 各品阶基础伤害
    pub cooldown: [f32; 4],        // 各品阶攻击间隔（秒）
    pub range: f32,                // 攻击距离（世界单位）
    pub crit_mult: f32,
    pub arc_deg: f32,              // 近战横扫弧度；thrust 为 true 时忽略
    pub thrust: bool,              // 近战突刺（直线）
    pub pellets: u8, pub spread_deg: f32,
    pub pierce: u8,
    pub projectile_speed: f32, pub proj_radius: f32,
    pub explosion_radius: f32,
    pub knockback: f32,
    pub burn: f32, pub chill: f32, pub chain: u8,
    pub price: [i32; 4],
    pub look: WeaponLook,
}

pub enum ItemId { /* 36 个 */ }
pub struct ItemDef {
    pub id: ItemId, pub name: Text, pub desc: Text,
    pub mods: &'static [(Stat, [i32; 4])],    // 各品阶属性修正（0 表示该品阶无此修正）
    pub effect: ItemEffect,                   // 特殊效果，无则 ItemEffect::None
    pub price: [i32; 4],
    pub rarity: u8,
}
pub enum ItemEffect { None, Magnet, Revive, BurnOnHit, ChillOnHit, ExtraProjectile,
                      Interest, CrateLuck, DodgeBlast, Thorns, HarvestBonus }

pub enum EnemyId { /* 14 种普通 + 4 个 Boss */ }
pub enum EnemyBehavior { Chaser, Runner, Tank, Shooter, Charger, Exploder, Splitter,
                         Healer, Burrower, Wraith, Turret, Swarm,
                         BossButcher, BossBrood, BossGolem, BossTyrant }
pub struct EnemyDef {
    pub id: EnemyId, pub name: Text,
    pub hp: f32, pub speed: f32, pub damage: f32, pub radius: f32,
    pub behavior: EnemyBehavior,
    pub armor: f32, pub knockback_resist: f32,
    pub drop: u8,                  // 材料掉落权重
    pub boss: bool,
    pub look: EnemyLook,
}

pub struct WaveDef {
    pub duration: f32,                       // 20s → 60s
    pub budget: f32,                         // 每秒刷怪点数
    pub pool: &'static [(EnemyId, u16)],     // 权重表
    pub elite_chance: f32,
    pub boss: Option<EnemyId>,
    pub hp_mult: f32, pub dmg_mult: f32,
}
pub static WAVES: [WaveDef; WAVE_COUNT as usize];
```

`Look` 枚举（`CharacterLook` / `WeaponLook` / `EnemyLook`）由数据层定义变体与调色板，
表现层按变体生成体素模型；数据层不关心几何。

### 3.3 模拟状态（src/sim）

```rust
pub enum Phase { Arena, LevelUp, Shop, Victory, Defeat }
pub struct MoveInput { pub x: f32, pub y: f32 }      // 方向，长度 ≤ 1
pub struct RunConfig { pub character: CharacterId, pub weapon: WeaponId,
                       pub danger: u8, pub seed: u64 }

pub struct Player {
    pub x: f32, pub y: f32, pub vx: f32, pub vy: f32,
    pub facing: f32,                 // 弧度
    pub hp: f32, pub max_hp: f32, pub radius: f32,
    pub invuln: f32, pub hurt_flash: f32,
    pub alive: bool, pub revives: u8,
    pub level: u32, pub xp: i32, pub xp_next: i32,
    pub materials: i32,
    pub pickup_range: f32,
    pub walk_cycle: f32,             // 表现层动画相位
}

pub struct WeaponInst {
    pub def: WeaponId, pub tier: u8,             // tier 1..=4
    pub cooldown: f32, pub cooldown_total: f32,  // 距下次攻击 / 本次攻击总间隔
    pub aim: f32,                                // 当前瞄准角
    pub swing: f32,                              // > 0 表示近战挥砍动画进行中（倒计时）
    pub swing_dir: f32,                          // +1 / -1 交替
    pub idle_angle: f32,                         // 待机时绕身角度
}

pub enum AiState { Spawning, Chase, Windup, Dash, Recover, Shoot, Burrowed, Emerge, Flee, Idle }

pub struct Enemy {
    pub uid: u32, pub kind: EnemyId,
    pub x: f32, pub y: f32, pub vx: f32, pub vy: f32,
    pub hp: f32, pub max_hp: f32, pub radius: f32, pub facing: f32,
    pub elite: bool,
    pub state: AiState, pub state_time: f32, pub attack_cd: f32,
    pub hit_flash: f32,
    pub burn: f32, pub burn_dps: f32, pub chill: f32,
    pub anim: f32, pub phase: u8,
    pub dash_x: f32, pub dash_y: f32,
    pub alive: bool,
}

pub enum ProjStyle { Bullet, Pellet, Arrow, Bolt, Orb, Fireball, IceShard, Spark,
                     Grenade, Spore, Venom, BossOrb }

pub struct Projectile {
    pub x: f32, pub y: f32, pub vx: f32, pub vy: f32,
    pub radius: f32, pub damage: f32, pub crit: bool,
    pub pierce_left: u8, pub life: f32,
    pub from_player: bool,
    pub weapon: Option<WeaponId>, pub style: ProjStyle,
    pub explosion: f32, pub burn: f32, pub chill: f32, pub chain: u8,
    pub last_hit: u32, pub hit_count: u8,
}

pub enum PickupKind { Material, Health, Crate }
pub struct Pickup { pub x: f32, pub y: f32, pub vx: f32, pub vy: f32,
                    pub kind: PickupKind, pub value: i32, pub age: f32, pub magnet: bool }

pub enum HazardKind { Spawn(EnemyId, bool), Explosion, Slam, Spore, BossRing }
pub struct Hazard { pub x: f32, pub y: f32, pub radius: f32,
                    pub delay: f32, pub total: f32, pub damage: f32, pub kind: HazardKind }

pub enum UpgradeKind { Stat(Stat), Weapon(WeaponId, u8) }
pub struct UpgradeChoice { pub kind: UpgradeKind, pub tier: u8, pub delta: i32 }

pub enum OfferKind { Weapon(WeaponId, u8), Item(ItemId, u8) }
pub struct Offer { pub kind: OfferKind, pub price: i32, pub locked: bool, pub sold: bool }

pub struct ItemInst { pub def: ItemId, pub tier: u8 }
pub struct Stats { pub values: [i32; STAT_COUNT] }

pub enum SimEvent {
    WaveStarted { wave: u32 }, WaveCleared { wave: u32 },
    EnemySpawned { uid: u32, kind: EnemyId, x: f32, y: f32 },
    EnemyHit { uid: u32, x: f32, y: f32, amount: f32, crit: bool, weapon: Option<WeaponId> },
    EnemyKilled { uid: u32, kind: EnemyId, x: f32, y: f32, boss: bool },
    PlayerHit { amount: f32, x: f32, y: f32 }, PlayerDodged { x: f32, y: f32 },
    PlayerHealed { amount: f32 }, PlayerDied, PlayerRevived,
    MeleeSwing { slot: u8, weapon: WeaponId, x: f32, y: f32, aim: f32, arc: f32, thrust: bool },
    ShotFired { slot: u8, weapon: WeaponId, x: f32, y: f32, aim: f32 },
    EnemyShot { x: f32, y: f32 },
    Explosion { x: f32, y: f32, radius: f32 },
    Pickup { kind: PickupKind, x: f32, y: f32, value: i32 },
    LevelUp { level: u32 },
    BossSpawned { kind: EnemyId }, BossPhase { kind: EnemyId, phase: u8 },
    ShopBought { offer: usize }, ShopSold, ShopRerolled,
    WeaponMerged { weapon: WeaponId, tier: u8 },
    CrateOpened { item: ItemId, tier: u8 },
    StatusApplied { uid: u32, burn: bool, chill: bool },
    Chain { x0: f32, y0: f32, x1: f32, y1: f32 },
}

pub struct RunSummary { pub wave: u32, pub kills: u32, pub materials: i32,
                        pub damage_dealt: f32, pub damage_taken: f32,
                        pub level: u32, pub time: f32, pub victory: bool,
                        pub character: CharacterId, pub danger: u8 }

pub struct Sim {
    pub config: RunConfig, pub rng: Rng, pub time: f32,
    pub phase: Phase, pub wave: u32, pub wave_time: f32, pub wave_len: f32,
    pub player: Player, pub stats: Stats,
    pub weapons: Vec<WeaponInst>,      // len ≤ MAX_WEAPONS
    pub items: Vec<ItemInst>,
    pub enemies: Vec<Enemy>,           // 上限 MAX_ENEMIES
    pub projectiles: Vec<Projectile>,  // 上限 MAX_PROJECTILES
    pub pickups: Vec<Pickup>,          // 上限 MAX_PICKUPS
    pub hazards: Vec<Hazard>,          // 上限 MAX_HAZARDS
    pub choices: Vec<UpgradeChoice>,   // LevelUp 阶段 4 项
    pub offers: Vec<Offer>,            // Shop 阶段 4 项
    pub pending_levelups: u32,
    pub reroll_count: u32,
    pub kills: u32, pub damage_dealt: f32, pub damage_taken: f32,
    pub boss_uid: Option<u32>,
    pub spawn_accum: f32,
    events: Vec<SimEvent>, next_uid: u32,
}

impl Sim {
    pub fn new(config: RunConfig) -> Self;
    pub fn step(&mut self, dt: f32, input: MoveInput);
    pub fn drain_events(&mut self) -> alloc::vec::Drain<'_, SimEvent>;

    pub fn choose_upgrade(&mut self, index: usize) -> bool;
    pub fn buy(&mut self, offer: usize) -> bool;
    pub fn sell_weapon(&mut self, slot: usize) -> bool;
    pub fn sell_item(&mut self, index: usize) -> bool;
    pub fn reroll(&mut self) -> bool;
    pub fn toggle_lock(&mut self, offer: usize) -> bool;
    pub fn next_wave(&mut self) -> bool;

    pub fn reroll_cost(&self) -> i32;
    pub fn stat(&self, stat: Stat) -> i32;
    pub fn wave_time_left(&self) -> f32;
    pub fn summary(&self) -> RunSummary;
}

pub fn bot_move(sim: &Sim) -> MoveInput;   // 自动走位：远离敌人重心、靠近掉落
pub fn bot_menu(sim: &mut Sim);            // 自动做菜单决策：选升级、买得起就买、下一波
```

`drain_events` 的返回类型用标准库的 `std::vec::Drain<'_, SimEvent>`。

### 3.4 规则

- 阶段流转：`Arena`（计时结束 → 清场、吸取场上材料）→ 有待处理升级则 `LevelUp`（选完仍有则继续）
  → `Shop` → `next_wave()` → 下一波 `Arena`；第 20 波清场后 `Victory`；玩家 HP ≤ 0 → `Defeat`。
- 武器自动攻击：近战在范围内有敌人时按弧度/直线横扫；远程向最近敌人发射。
  最多 6 把。品阶 I–IV。同名同品阶武器自动合并为高一品阶（IV 封顶）。
- 伤害 = 武器基础 × (1 + Damage%) × (1 + 近战% 或 远程%)；暴击率 = 5% + CritChance%，
  暴击倍率由武器决定。护甲减伤 = armor / (armor + 15)（负护甲增伤）。闪避上限 60%。
  生命窃取按 LifeSteal% 概率每次命中回 1 点。回复 = HpRegen × 0.2 HP/秒。
- 敌人从场地边缘出现，先有 `HazardKind::Spawn` 预警再落地；精英与 Boss 按波次表。
  Boss 在第 5 / 10 / 15 / 20 波。
- 掉落：材料（同时给经验）、生命球、宝箱。拾取范围 = 基础 + Range。
- 升级：经验达标 → 四选一（属性提升按品阶，或一把新武器；武器已满 6 把时不再出现武器项）。
- 商店：4 个货架（武器或道具，品阶随波次与 Luck）；刷新费用随次数递增；
  锁定保留到下一波商店；出售返还 50%；买不起/已售/武器已满且无法合并时 `buy` 返回 false。
- 危险等级 0–5：敌人生命与伤害按等级放大。
- 随机数：自带的可设种 PRNG（xorshift 或 PCG），同种子同输入必须完全复现。
- 稳态 `step` 不分配：所有池在 `new` 时 `with_capacity` 到上限并复用。

### 3.5 内容规模与平衡目标

- 10 个角色（各有初始属性、武器池、一个特性；部分需解锁）。
- 24 把武器（12 近战 + 12 远程），36 个道具，14 种普通敌人 + 4 个 Boss，20 波。
- 每个定义都带中英双语名称与说明。
- 平衡：危险 0 下，自动 bot 用默认角色应能打到第 6 波以上；原地不动的 bot 应在第 5 波前死亡。
  整局约 20–25 分钟。

## 4. 测试

- `tests/sim_*.rs`：模拟层集成测试（伤害公式、暴击、护甲、闪避、刷怪、敌人行为、
  武器节奏、穿透、拾取、升级生成与应用、商店价格/刷新/锁定/出售/合并、
  多随机种整局 bot 跑到 Victory 或 Defeat、每 N 步检查不变量、稳态零分配）。
- `tests/playthrough.rs`：无头 App（`App::headless` / `FramebufSurface`）跑完整流程
  （标题 → 选角 → 选武器 → 战斗 → 升级 → 商店 → 下一波 → 死亡/通关 → 重开）。
- `examples/snapshot.rs`：无头导出 PNG，人工目检。

## 5. 并行开发协议

- 每个实现者在自己的一份工作副本里干活：`.agents/<name>/`，它是主目录的拷贝，
  `Cargo.toml` 里的路径依赖已改成绝对路径，`.cargo/config.toml` 的 `target-dir`
  指向主目录的 `target`（共享依赖产物）。
- 只改自己负责的文件；`src/lib.rs` 由集成者维护。完成后把负责的文件拷回主目录。
- 报告里写：改了哪些文件、公开 API 与本契约的差异（若有）、如何验证、已知问题。

## 6. 表现层（src/view）

### 6.1 分层

竞技场画面自下而上四层，放在同一个容器里：

1. `ArenaGround`：自定义 `#[view]`，全分辨率矢量。地面、场地边界、地面贴花、角色脚下的软阴影。
2. `StackViewport`（`mirui-sprite-stack`）：体素角色层。**不挂 `ViewportContent`**（舞台模式）：
   帧保持 `AlphaMode::Blend`，以 `SourceOver` 合成到地面之上；一旦挂 content，帧会被强制成
   `AlphaMode::Opaque`，全分辨率矢量地面就透不出来了。视口自身不能设 `bg_color`。
3. `ArenaFx`：自定义 `#[view]`，全分辨率矢量。子弹、刀光、爆炸环、预警圈、拾取物、伤害数字、血条。
4. HUD：`ui!` 组件树。

三层共用一台相机：`Camera { center, yaw, pitch, scale, focal_distance: None, range }`。
表现层提供 `ArenaCamera`：相机参数 + 世界坐标到视口坐标的映射；地面与特效两个 view 用它投影，
`StackViewport` 用同一个 `Camera`。映射以 `mirui_sprite_stack::ViewProjection::from_camera` 为准，
实现者必须让矢量层与体素层用同一份投影计算，逐像素对齐。

### 6.2 体素角色

- 模型是**编译期静态**：`PreparedSpriteStack<'static>` + `SparseLevel` + `StackSample`，由
  `src/view/models/{sculpt,palette,player,foes}.rs` 里的 `const fn` 雕刻/打包/烘焙，不 `Box::leak`、
  启动零开销。
- 对外契约（`src/view/models/mod.rs`）：
  `VoxelModel { stack, light, dark, outline, layers, radius }`、
  `ModelKind::{Player(CharacterId), Enemy(EnemyId)}`、
  `model(kind) -> &'static VoxelModel`（穷举 `match`，O(1)、零分配）。
- 尺度：普通模型 1 世界单位/体素（`spacing_q8 = 256`），Boss 2 单位/体素（512）。
  枢轴在雕刻中心（X/Y 居中），`z = 0` 是地面层且第 0 层必定存在，所以飞行单位可以整体抬高姿态。
  `radius` 是从枢轴量出来的真实占地半径（与模拟层碰撞半径的比值落在 0.85–1.29，测试卡 0.7–1.45）。
- 模型清单：10 个角色（按 `CharacterLook` 换体型、帽子、配饰、调色板）+ 14 种敌人 + 4 个 Boss。
  精英变体、武器小模型、场地装饰**没有实现**。
- 绘制：舞台模式下每个可见演员是一个 `StackVisual::from_model` 成员，由 `#[system(order = Animation)]`
  按存在位掩码做增删（最近 128 个上限 + 屏外剔除，`STAGE_CAPACITY` 为 192）。
  **舞台模式会忽略 `SampledStyle`**（无 content 时走 `prepare_sampled`），所以描边、双调色板明暗、
  `scale` 都不生效——深度线索必须烘进模型自己的调色板索引（顶面/侧面用不同索引）。
  采样渲染每个格子最多 8×8 采样，格子宽于约 8 px 时会留下被描边色填充的针孔（只在放大时出现）。
- 相机与分辨率：pitch 55°、yaw 0、`scale = 1`（1 帧像素/世界单位），
  `Resolution::Integer { limit: [640, 360], minimum: [320, 180], scale: 2 }`——
  640×360 的体素帧 2× 贴进 1280×720，矢量地面与特效保持全分辨率。
- 姿态：位置 `[x, 0, z]`（世界 x/y 映射到舞台 x/z），`yaw` 为朝向（度），行走起伏与受击闪白用姿态与
  `with_flash` 表达；震屏只能平移（舞台模式没有 roll）。
- 模型接触表：`cargo run --example model_sheet` 输出到 `.local/models/`。

### 6.3 矢量地面与特效

- 圆用静态单位圆路径 + `Transform::scale`，不每帧构造路径；线用 `DrawCommand::Line`；弧用 `Arc`；
  文字用 `GlyphRun`，字形缓冲复用。
- 特效状态（粒子、伤害数字、震屏、残留贴花）放长生命周期定长缓冲，按事件生成、按寿命回收。
- 相机平滑跟随玩家并限制在场地边界内；震屏通过相机偏移实现。

## 7. 应用状态与界面（src/model.rs、src/ui）

### 7.1 模型

```rust
#[model]
pub struct Game {
    #[observe] pub screen: Screen,
    #[observe] pub lang: Lang,
    #[observe] pub paused: bool,
    #[observe] pub frame: u32,
    #[observe] pub revision: u64,
    #[observe] pub selected_character: CharacterId,
    #[observe] pub selected_weapon: WeaponId,
    #[observe] pub danger: u8,
    #[observe] pub hud: HudView,            // 生命、经验、等级、材料、波次、倒计时、Boss 血量
    #[observe] pub choices: [ChoiceView; 4],
    #[observe] pub offers: [OfferView; 4],
    #[observe] pub weapons: [WeaponView; 6],
    #[observe] pub items: ModelList<ItemView>,
    #[observe] pub stats: [i32; STAT_COUNT],
    #[observe] pub reroll_cost: i32,
    #[observe] pub summary: Option<RunSummary>,
    pub sim: Sim,                           // 非观察字段
    pub input: InputState,
    pub fx: Fx,
}
```

`HudView` / `ChoiceView` / `OfferView` / `WeaponView` / `ItemView` 是普通 Rust 结构体。
界面只读观察字段；模拟层只在 `step` 系统里写。

观察字段的变更通知靠「`#[model] impl` 方法内的写入 + 快照比对」触发，所以：
**对观察字段的所有写都放在 `#[model] impl Game` 的方法里**（例如 `fn tick(&mut self, now_ms: u64)`、
`fn choose_upgrade(&mut self, index: usize)`），系统与事件处理器只通过句柄调用这些方法，
不在闭包里直接赋值观察字段。`sim` 是非观察字段，可以在同一方法里 `self.sim.step(..)`。

### 7.2 每帧流程

1. 输入：`app.on_event(Key::EVENT, input::key::callback(game.clone()))` 全局接按键
   （`mirui::input::event::input::Key`，带 `physical` / `pressed` / `repeat`）；
   `#[event] fn key(event: event!(Key), game: model!(Game)) -> bool` 更新 `InputState`，
   移动方向为归一化按键向量。同样用 `on_event` 接 `HostFocusChanged` / `HostVisibilityChanged`。
2. `#[system] fn step_game(game: model!(Game), ...)`：用 `clock_now_ns()` 差分取 `dt`（钳制到 ≤ 1/30），
   调用 `game.tick(now_ms)`；`tick` 内部在未暂停且处于战斗阶段时 `sim.step(dt, input)`，
   把 `sim.drain_events()` 转成特效与音效，把 HUD 相关值写进观察字段，`frame` 与 `revision` 自增。
3. 视图按 `frame` / `revision` 重绘（`#[view]` 的 `invalidation` 只有 `Visual` / `Layout`，
   没有「每帧」选项，所以必须 watch 一个每帧变化的观察字段）。

### 7.3 界面

- 每个界面一个 `#[compose]` 函数，用 `visible: ${ game.screen() == Screen::X }` 切换；
  升级、商店、暂停等 overlay 用 `Position::Absolute`。
- 组件用 `Text` / `Button` / `Row` / `Column` / `View` / `Icon`；样式走 `StyleSheetPlugin` 的 class 与
  `style!` 预设；动效走 `animate:`（`SNAPPY` / `BOUNCY` / `INTERACTIVE`）。
- 选角与选武器界面的 3D 预览用第二个 `StackViewport`。
- 键盘：WASD / 方向键移动，Esc / P 暂停，1–4 选升级，Enter 确认，Tab 切属性面板；鼠标可点所有按钮。

## 8. 音频（src/audio.rs）

用 `AudioBank` + `AudioCue::new(id, Score::new(..))` 合成全部音效，不带音频文件。
通过 `res!(optional AudioHandle)` 取句柄：`play(cue)`、`tone(..)`、`set_muted`、`set_master_gain`。
事件到音效的映射在 `step` 系统里完成。设置里可调音量与静音。

## 9. 存档（src/save.rs）

`#[model(persistence(key = "potato_bro"))]` + `#[persist]` 字段：各角色最高波次、总击杀、解锁状态、
语言、音量、震屏开关。桌面用 `FileStorage::open("potato-bro.mirui")`，Web 用
`LocalStorageStorage::with_prefix(..)`；`PersistencePlugin::new(storage).autosave(500)` 在
`add_model` 之前安装。

## 10. 双端入口

- `examples/desktop.rs`：`App::new(SdlSurface::new(.., 1280, 720))` + `install(&mut app, storage)` + `app.run()`。
- `src/web.rs`：`WebCanvasSurface` + `App::with_factory(surface, WebCanvasRendererFactory::new())` +
  同一个 `install()`；配 `index.html` 与 `Trunk.toml`。
- 本机没有 wasm32 目标与 trunk：Web 端只做源码级对齐，无法在本机编译验证，交付时如实说明。

## 11. 验收清单

- `cargo check --lib`、`cargo test`、`cargo fmt --check` 通过。
- 模拟层测试全绿，含多随机种整局 bot、原地不动 bot、稳态零分配。
- 无头整局回放：标题 → 选角 → 选武器 → 战斗 → 升级 → 商店 → 下一波 → 死亡/通关 → 重开。
- 快照 PNG 目检：标题、选角、战斗（含 Boss）、升级、商店、暂停、结算；中英两种语言各看一遍。
- 所有界面字符串用到的字符都在字库里。

## 12. 字体与 i18n

### 12.1 字体

- UI 字体是本项目自烘的 Ark Pixel 12px Mono zh-Hans 图集：`assets/fonts/play_ui.mirx`
  （OFL 1.1，许可文本 `assets/fonts/ArkPixel-OFL.txt`）。4 档 1-bit 覆盖率图，设计 ppem
  12 / 16 / 18 / 24 合并进同一个 FONT chunk；**6,414 个映射字符**、2,808,656 字节。
  字符集清单：`assets/fonts/potato_charset.txt`（可打印 ASCII + UI 标点 + `src/` 现有字面量字符
  + GB2312 一二级汉字 + 梗字表 + 游戏词表，∩ Ark 真实 cmap；汉字 6,286 个，其中 GB2312 一级 3,583 个）。
- Ark 缺 172 个 GB2312 一级汉字（`避 窗 杀 奖 即 势 塑 垫 俊 …`），文案已经在用其中 8 个
  （`即 拖 杀 滚 热 班 蛮 避`）。补丁字库 `assets/fonts/play_ui_patch.mirx`（Fusion Pixel 12px
  Mono zh-Hans，OFL 1.1，许可文本 `assets/fonts/FusionPixel-OFL.txt`）只烘 Ark 没有的字符：
  **342 个映射字符**、164,092 字节，清单 `assets/fonts/potato_charset_patch.txt`。
  省略号回退字体 `typography_ellipsis.mirx` 已删除，`…` 由主字库提供。来源、版本、SHA256
  与不可用字符清单见 `assets/fonts/PROVENANCE.md`。
- 重烘命令：`POTATO_BAKE_CONFIRM=1 tools/bake_font.sh`（内部 `icu bake-font` ×4 ×2 个字体 + 合并）；
  只想试烘就 `POTATO_BAKE_DIR=<绝对路径> tools/bake_font.sh`，脚本默认拒绝覆盖仓库里的字库。
  **必须走这个脚本**：这么宽的图集（6.4k 字形、~0.9 MB shaping）如果直接用 `icu bake-font` 产出，
  会被 `mirx::Reader::open` 的默认 `PayloadLimits::EMBEDDED`（≤4096 字形、≤512 KiB shaping）拒绝；
  合并步骤用 `Document::push_font` 写成非 CRITICAL chunk，才能被现有加载路径直接读取。
- 注册：`Font::from_mirx("ArkPixel", 12, include_bytes!("../assets/fonts/play_ui.mirx"),
  &mirx::reader::PayloadLimits::HOST)` → `FontManager::new(MaxSize::Unbound, ui_font.clone())` →
  `with_static(FontToken::Default, ui_font)` → 补丁字库 `with_static(FontToken::FALLBACK, patch)` →
  `app.with_fonts(fonts)`。`font` / `font_size` / `text_color` 是 Style 字段，沿父链继承，在根上设。
- 字号：12 / 16 / 18 / 24 命中同 ppem 的覆盖率图，像素级精确；48 由 24 档 ×2 得到，同样精确；其余字号
  取最近字重再重采样。2× 屏按 `ceil(font_size × scale)` 选字重：12 / 24 / 48 仍然精确，16 / 18 从
  24 档重采样（清晰但略软）。16 / 18 档是 12 px 像素网格的非整数倍栅格化，笔画粗细略不匀。
- 回退只到补丁字库：主字库没有的字符由 `FontToken::FALLBACK` 补；两套字库都没有的字符只能落到
  notdef 字形（画不出原字）。图集**没有**的符号：`✓ ✗ ∞ ≈ ≠ ≤ ≥`（以及 143 个生僻 GB2312 汉字，
  以 `assets/fonts/PROVENANCE.md` 为准）；文案不要用它们。
- `tests/font_coverage.rs` 扫描 `src/` 下所有字符串字面量，逐字符断言主字库或补丁字库
  `map_char(c).is_some()`（移植 `src/gallery/play/font.rs` 的 `literal_chars` 与
  `play_font_draws_every_game_string`）。

### 12.2 i18n

- 用 mirui 自带 i18n：`tr!(en: "Start", zh: "开始")` 生成 `Phrase`，常量、零查找、随 locale 响应式切换；
  仓库里的游戏都用它写界面文案。
- 安装：`let i18n = I18n::new(Locale::ZhCn); let locale = i18n.locale_signal(); app.add_resource(i18n);`，
  `Signal<Locale>` 存在 `Game` 模型里（普通 Rust 字段），`set_lang` 翻转它；已挂载的 `Text` 由
  `i18n_dirty_system` 重新解析。
- 带参数的动态文本：自己取短语再格式化进有界纯文本，例如
  `Text(text: ${ format_args!("{} {}", wave.get(), game.hud().wave) }, capacity: 24)`
  （有界存储拒绝 Localized 内容）。
- 数据层的中英 `Text` 元组保持不变（模拟层不依赖 mirui）；界面层把元组转成 `Phrase` 或按观察到的
  locale 选择。
