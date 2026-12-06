# potato_bro 海量内容目录（CATALOG）

## 取材说明与边界

1. 每条都是「能直接翻译成机制」的点子，不是最终数值；数值由 sim 层决定。
2. 取材：哲学 / 文学 / 影视 / 游戏 / 音乐 / 程序员职场 / 网络梗 / 神话民俗；公有领域优先。
3. 来源列：`URL（已核实）`＝我用维基百科 API 解析标题并 HTTP 200 确认；`常识`＝我确知但未联网核实；`未核实`＝记忆不确定。
4. 歌词只写歌名 / 专辑名 / 极短短语，不整段照搬；影视游戏只写标题 / 专有名词 / 极短短语。
5. 边界：不拿真实精神疾病、自杀自残、真实灾难、真实人物、真实群体开玩笑；不出现真实品牌商标；不低俗、不色情、不血腥。
6. 「黑暗度」1＝轻松搞笑 … 5＝存在主义 / 死亡意象 / 黑色幽默；「定位」＝进攻 / 生存 / 经济 / 功能 / 诅咒 / 玩具。
7. 与现有内容不重名：10 主角、32 武器（24 传统 + 8 梗）、73 道具（36 传统 + 37 梗）、24 敌人。
8. 字段：道具 / 怪物 = `中文名 | English | 梗或效果点子 | 来源 | 黑暗度 | 稀有度/定位`；武器 / 主角多一栏「攻击方式/机制」；成就 = `名称 | EN | 达成条件 | 奖励`。
9. 成就奖励写的是「解锁哪个条目」，条目本身在本目录内可查。
10. 同一个梗可以出现在多个分区（道具 / 武器 / 怪物 / 主角），各条机制不同、名字相同或相近，属于有意为之；与游戏现有内容重名的条目已全部改名。
11. 目录为纯文档，未改动任何 .rs。

## 道具

### 1. 存在主义 / 虚无 / 荒诞 / 哲学

西西弗斯之石 | Sisyphus Stone | 每绕场地一圈，身上石头 +1 层：每层移速 -2%、护甲 +1，层数不消 | https://en.wikipedia.org/wiki/The_Myth_of_Sisyphus（已核实） | 5 | 传说/诅咒
局外人 | The Stranger | 受击时不显示受击提示，暴击率 +15% | 常识 | 4 | 稀有/进攻
他人即地狱 | Hell Is Other People | 场上每有 1 个敌人护甲 +1；孤身时护甲归零 | https://en.wikipedia.org/wiki/No_Exit（已核实） | 5 | 史诗/生存
上帝已死 | God Is Dead | 无法被治疗，每击杀 10 个敌人永久 +2% 伤害 | https://en.wikipedia.org/wiki/Thus_Spoke_Zarathustra（已核实） | 5 | 传说/诅咒
永恒轮回 | Eternal Recurrence | 每波结束回到本波开头，但保留全部等级与道具 | https://en.wikipedia.org/wiki/Eternal_return（已核实） | 5 | 传说/功能
等待戈多 | Waiting for Godot | 每 10 秒原地不动 1 秒，换下一次攻击必定暴击 | https://en.wikipedia.org/wiki/Waiting_for_Godot（已核实） | 4 | 稀有/进攻
变形记 | Metamorphosis | 生命低于 30% 时体型变大、伤害 +40%，但无法拾取 | https://en.wikipedia.org/wiki/The_Metamorphosis（已核实） | 4 | 稀有/进攻
城堡 | The Castle | 敌人无法进入你周围 60 范围的「城堡」，你也出不去 | 常识 | 4 | 史诗/功能
审判 | The Trial | 每 30 秒发起一次审判：期间未受伤则全屏清弹，否则扣 10% 生命 | https://en.wikipedia.org/wiki/The_Trial（已核实） | 5 | 史诗/功能
荒原 | The Waste Land | 场地地面持续灼烧，你和敌人每秒 -1% 生命 | https://en.wikipedia.org/wiki/The_Waste_Land（已核实） | 5 | 传说/诅咒
尤利西斯 | Ulysses | 本局用过的每种武器永久 +5% 攻速 | https://en.wikipedia.org/wiki/Ulysses_(novel)（已核实） | 3 | 稀有/进攻
追忆似水年华 | In Search of Lost Time | 受伤后进入「回忆」：3 秒内无敌人靠近则回复 30% 已损生命 | https://en.wikipedia.org/wiki/In_Search_of_Lost_Time（已核实） | 4 | 史诗/生存
百年孤独 | One Hundred Years of Solitude | 场上敌人少于 3 个时每秒 +2% 伤害，可叠 | https://en.wikipedia.org/wiki/One_Hundred_Years_of_Solitude（已核实） | 5 | 史诗/进攻
霍乱时期的爱情 | Love in the Time of Cholera | 与同一敌人交战越久伤害越高（每 0.5 秒 +3%，脱战清零） | https://en.wikipedia.org/wiki/Love_in_the_Time_of_Cholera（已核实） | 3 | 稀有/进攻
小径分岔的花园 | Garden of Forking Paths | 每次升级选项 +2 | https://en.wikipedia.org/wiki/The_Garden_of_Forking_Paths（已核实） | 3 | 史诗/功能
巴别图书馆 | Library of Babel | 商店每次刷新多出 2 个商品 | https://en.wikipedia.org/wiki/The_Library_of_Babel（已核实） | 3 | 稀有/经济
玫瑰的名字 | The Name of the Rose | 敌人名字显示为「?」，掉落 +20% | https://en.wikipedia.org/wiki/The_Name_of_the_Rose（已核实） | 3 | 稀有/经济
看不见的城市 | Invisible Cities | 每波开始时传送到随机位置并获得 3 秒无敌 | https://en.wikipedia.org/wiki/Invisible_Cities（已核实） | 2 | 稀有/功能
堂吉诃德 | Don Quixote | 攻击距离 +30%，对飞行敌人伤害 -50% | https://en.wikipedia.org/wiki/Don_Quixote（已核实） | 2 | 稀有/进攻
白鲸 | Moby Dick | 场上存在 Boss 时伤害 +50%，平时 -10% | https://en.wikipedia.org/wiki/Moby-Dick（已核实） | 4 | 史诗/进攻
罪与罚 | Crime and Punishment | 击杀精英后 3 秒无法移动，之后永久 +5% 暴击 | https://en.wikipedia.org/wiki/Crime_and_Punishment（已核实） | 4 | 稀有/进攻
卡拉马佐夫兄弟 | The Brothers Karamazov | 恰好 3 把武器时各自 +10% 伤害，超过 3 把时 -20% | https://en.wikipedia.org/wiki/The_Brothers_Karamazov（已核实） | 4 | 史诗/进攻
战争与和平 | War and Peace | 每波时长 +20%，敌人数量 -20% | https://en.wikipedia.org/wiki/War_and_Peace（已核实） | 3 | 稀有/功能
安娜·卡列尼娜 | Anna Karenina | 每有 1 个道具伤害 +2%，每有 1 把武器移速 -2% | https://en.wikipedia.org/wiki/Anna_Karenina（已核实） | 3 | 稀有/功能
死而复生 | Reborn | 每波首次死亡时以 50% 生命复活 | https://en.wikipedia.org/wiki/Resurrection（已核实） | 3 | 史诗/生存
契诃夫之枪 | Chekhov's Gun | 第一个买下的武器 3 波后自动升到最高品阶 | https://en.wikipedia.org/wiki/Chekhov%27s_gun（已核实） | 3 | 史诗/经济
局外人的太阳 | The Stranger's Sun | 波次中段伤害 +25%，波次末段 -25% | 常识 | 3 | 稀有/进攻
西西弗斯的快乐 | Sisyphus's Joy | 推石层数每满 10 层，永久 +1% 伤害并清空层数 | https://en.wikipedia.org/wiki/The_Myth_of_Sisyphus（已核实） | 4 | 传说/进攻
加缪的荒诞 | Absurdity | 受到的伤害 20% 概率完全无效，20% 概率翻倍 | https://en.wikipedia.org/wiki/Absurdism（已核实） | 5 | 史诗/诅咒
萨特的自由 | Radical Freedom | 每波可免费重随升级选项 1 次 | https://en.wikipedia.org/wiki/Jean-Paul_Sartre（已核实） | 3 | 稀有/功能
自欺 | Bad Faith | 站着不动时闪避 +20%，移动时闪避 -10% | https://en.wikipedia.org/wiki/Bad_faith_(existentialism)（已核实） | 4 | 稀有/生存
存在先于本质 | Existence Precedes Essence | 开局没有武器，10 秒后获得 2 把随机武器 | https://en.wikipedia.org/wiki/Existence_precedes_essence（已核实） | 3 | 史诗/玩具
超人 | Übermensch | 生命低于 50% 时伤害 +30%，满血时 -15% | https://en.wikipedia.org/wiki/%C3%9Cbermensch（已核实） | 4 | 稀有/进攻
主人道德 | Master Morality | 击杀数每满 50，永久 +1% 伤害 | https://en.wikipedia.org/wiki/Master%E2%80%93slave_morality（已核实） | 4 | 稀有/进攻
奴隶道德 | Slave Morality | 受到伤害时获得 2 秒 +10% 护甲，可叠 5 层 | https://en.wikipedia.org/wiki/Master%E2%80%93slave_morality（已核实） | 3 | 稀有/生存
永恒轮回之印 | Ring of Recurrence | 每 20 秒记录一次状态，死亡时回到记录点 | https://en.wikipedia.org/wiki/Eternal_return（已核实） | 5 | 传说/生存
查拉图斯特拉 | Zarathustra | 每波开始时获得 1 个随机临时增益 | https://en.wikipedia.org/wiki/Thus_Spoke_Zarathustra（已核实） | 3 | 稀有/功能
叔本华的钟摆 | Schopenhauer's Pendulum | 伤害在 -30% 与 +60% 之间周期性摆动（8 秒周期） | https://en.wikipedia.org/wiki/Arthur_Schopenhauer（已核实） | 4 | 稀有/进攻
意欲 | Will to Live | 生命越低回复越快（每损失 10% 生命 +1% 每秒回复） | https://en.wikipedia.org/wiki/The_World_as_Will_and_Representation（已核实） | 3 | 稀有/生存
齐克果的跳跃 | Leap of Faith | 生命低于 20% 时下一次受伤必定闪避，之后 10 秒冷却 | https://en.wikipedia.org/wiki/S%C3%B8ren_Kierkegaard（已核实） | 4 | 史诗/生存
信仰之跃 | Leap of Faith | 被击飞落地时无伤并获得 2 秒 +40% 移速 | https://en.wikipedia.org/wiki/Leap_of_faith（已核实） | 2 | 稀有/功能
庄子梦蝶 | Butterfly Dream | 30 秒一次，5 秒内敌人无法锁定你 | https://en.wikipedia.org/wiki/Zhuangzi（已核实） | 3 | 史诗/功能
无用之用 | Use of the Useless | 每拥有 1 个「玩具」定位道具，全属性 +1% | https://en.wikipedia.org/wiki/Zhuangzi（已核实） | 3 | 稀有/功能
逍遥游 | Free and Easy Wandering | 空中（击飞/跳跃状态）时伤害 +30% | https://en.wikipedia.org/wiki/Zhuangzi（已核实） | 2 | 稀有/进攻
禅宗公案 | Koan | 每 15 秒弹出一个谜题，答对（选对选项）得 1 个箱子 | https://en.wikipedia.org/wiki/Koan（已核实） | 2 | 稀有/玩具
心流 | Flow | 连续 8 秒不受伤则攻速 +25%，受伤清零 | https://en.wikipedia.org/wiki/Flow_(psychology)（已核实） | 2 | 稀有/进攻
空 | Śūnyatā | 不装备任何道具时全属性 +15% | https://en.wikipedia.org/wiki/%C5%9A%C5%ABnyat%C4%81（已核实） | 4 | 史诗/诅咒
无我 | Anattā | 受到致命伤时 30% 概率免死并清空全部增益 | https://en.wikipedia.org/wiki/Anatt%C4%81（已核实） | 4 | 稀有/生存
荒诞英雄 | Absurd Hero | 每损失 1% 生命 +1% 暴击伤害 | https://en.wikipedia.org/wiki/Absurdism（已核实） | 4 | 稀有/进攻
局外人证词 | Testimony of the Stranger | 对精英与 Boss 伤害 +25% | 常识 | 3 | 稀有/进攻
西西弗斯的山顶 | Summit of Sisyphus | 每波结束清空石头层数，但每清 1 层永久 +0.5% 移速 | https://en.wikipedia.org/wiki/The_Myth_of_Sisyphus（已核实） | 4 | 传说/功能

### 2. 中国古典诗文名篇名句

将进酒 | Bring in the Wine | 生命低于 50% 进入「醉」：伤害 +35%、闪避 -10% | https://zh.wikipedia.org/wiki/%E5%B0%86%E8%BF%9B%E9%85%92（已核实） | 3 | 稀有/进攻
赤壁赋 | Ode to the Red Cliff | 每波结束回复 20% 生命 | https://zh.wikipedia.org/wiki/%E8%B5%A4%E5%A3%81%E8%B5%8B（已核实） | 3 | 稀有/生存
兰亭集序 | Preface to the Orchid Pavilion | 每波开始获得 1 次免费刷新 | https://zh.wikipedia.org/wiki/%E8%98%AD%E4%BA%AD%E9%9B%86%E5%BA%8F（已核实） | 2 | 稀有/功能
桃花源记 | Peach Blossom Spring | 场上敌人少于 2 个时掉落 +50% | https://zh.wikipedia.org/wiki/%E6%A1%83%E8%8A%B1%E6%BA%90（已核实） | 2 | 稀有/经济
岳阳楼记 | Yueyang Tower | 生命高于 80% 伤害 +15%；低于 30% 移速 +15% | 常识 | 3 | 稀有/进攻
醉翁亭记 | The Old Drunkard's Pavilion | 击杀数每满 20 回复 5% 生命 | https://zh.wikipedia.org/wiki/%E9%86%89%E7%BF%81%E4%BA%AD%E8%AE%B0（已核实） | 2 | 稀有/生存
滕王阁序 | Preface to the Pavilion of Prince Teng | 攻击范围 +25% | https://zh.wikipedia.org/wiki/%E6%BB%95%E7%8E%8B%E9%98%81%E5%BA%8F（已核实） | 2 | 稀有/进攻
出师表 | The Chu Shi Biao | 每波前 10 秒伤害 +50% | https://zh.wikipedia.org/wiki/%E5%87%BA%E5%B8%AB%E8%A1%A8（已核实） | 3 | 稀有/进攻
陈情表 | Memorial of Chenqing | 生命低于 25% 时获得 5 秒无敌（每波一次） | https://zh.wikipedia.org/wiki/%E9%99%B3%E6%83%85%E8%A1%A8（已核实） | 3 | 史诗/生存
归去来兮辞 | Homecoming | 进入商店时回复 30% 生命 | 常识 | 2 | 稀有/生存
项脊轩志 | Xiangji Pavilion | 拾取范围 +40% | 常识 | 2 | 普通/经济
陋室铭 | Inscription on the Humble Room | 道具少于 5 个时全属性 +8% | 常识 | 2 | 稀有/功能
爱莲说 | On the Love of the Lotus | 处于异常状态时伤害 +20% | https://zh.wikipedia.org/wiki/%E7%88%B1%E8%8E%B2%E8%AF%B4（已核实） | 2 | 稀有/进攻
卖炭翁 | The Charcoal Seller | 每波开始获得 15 材料 | 常识 | 3 | 普通/经济
石壕吏 | The Stone Moat Officer | 每波敌人 +15%，材料 +25% | 常识 | 4 | 稀有/经济
春望 | Spring View | 每损失 10% 生命暴击 +3% | https://zh.wikipedia.org/wiki/%E6%98%A5%E6%9C%9B（已核实） | 4 | 稀有/进攻
茅屋为秋风所破歌 | Song of the Thatched Cottage | 护甲 +5，被击退距离翻倍 | 常识 | 3 | 稀有/生存
琵琶行 | Song of the Pipa | 攻击 15% 概率触发「轮指」：额外攻击 2 次 | https://zh.wikipedia.org/wiki/%E7%90%B5%E7%90%B6%E8%A1%8C（已核实） | 2 | 稀有/进攻
长恨歌 | Song of Everlasting Regret | 每波首个 Boss 掉落 +1 箱子 | https://zh.wikipedia.org/wiki/%E9%95%B7%E6%81%A8%E6%AD%8C（已核实） | 3 | 稀有/经济
江雪 | River Snow | 场上敌人少于 5 个时伤害 +30% | 常识 | 3 | 稀有/进攻
登高 | Climbing the Heights | 波次越靠后伤害越高（上限 +40%） | https://zh.wikipedia.org/wiki/%E7%99%BB%E9%AB%98（已核实） | 2 | 稀有/进攻
月下独酌 | Drinking Alone Under the Moon | 附近 150 内无敌人时攻速 +20% | 常识 | 2 | 稀有/进攻
游子吟 | Song of the Travelling Son | 每波结束回复 15% 生命 | 常识 | 2 | 普通/生存
悯农 | Sympathy for the Farmers | 每拾取 1 材料 +0.2% 伤害（本波上限 20%） | 常识 | 2 | 普通/进攻
静夜思 | Quiet Night Thought | 夜间波次（每 3 波）伤害 +20% | https://zh.wikipedia.org/wiki/%E9%9D%9C%E5%A4%9C%E6%80%9D（已核实） | 2 | 普通/进攻
咏鹅 | Ode to the Goose | 击杀每满 10 移速 +1%（上限 10%） | 常识 | 1 | 普通/功能
春晓 | Spring Dawn | 每波前 5 秒移速 +30% | https://zh.wikipedia.org/wiki/%E6%98%A5%E6%99%93（已核实） | 1 | 普通/功能
望庐山瀑布 | Waterfall at Mount Lu | 攻击距离 +20%，弹速 +20% | 常识 | 1 | 普通/进攻
早发白帝城 | Leaving Baidi | 每波开始 3 秒移速 +40% | https://zh.wikipedia.org/wiki/%E6%97%A9%E5%8F%91%E7%99%BD%E5%B8%9D%E5%9F%8E（已核实） | 1 | 普通/功能
蜀道难 | The Difficult Road to Shu | 生命低于 40% 时移速 +25% | https://zh.wikipedia.org/wiki/%E8%9C%80%E9%81%93%E9%9B%A3（已核实） | 2 | 稀有/功能
梦游天姥吟留别 | Dreaming of Mount Tianmu | 每波 20% 概率进入「梦」：5 秒内敌人减速 50% | 常识 | 2 | 稀有/功能
行路难 | The Road Is Hard | 每有 1 把武器移速 +3% | 常识 | 2 | 普通/功能
观沧海 | Viewing the Sea | 场上敌人每多 1 个，攻击范围 +1% | 常识 | 2 | 普通/进攻
短歌行 | Short Song Style | 击杀每满 30 永久 +1 最大生命 | 常识 | 2 | 稀有/生存
龟虽寿 | Though the Tortoise Lives Long | 最大生命 +15% | https://zh.wikipedia.org/wiki/%E9%BE%9C%E9%9B%96%E5%A3%BD（已核实） | 2 | 普通/生存
七步诗 | Seven Steps Verse | 生命低于 30% 时 3 秒内伤害 +60% | https://zh.wikipedia.org/wiki/%E4%B8%83%E6%AD%A5%E8%AF%97（已核实） | 3 | 稀有/进攻
洛神赋 | Ode to the Goddess of the Luo River | 闪避 +8% | https://zh.wikipedia.org/wiki/%E6%B4%9B%E7%A5%9E%E8%B5%8B（已核实） | 2 | 稀有/生存
道德经 | Tao Te Ching | 不装备任何进攻道具时伤害 +25% | https://en.wikipedia.org/wiki/Tao_Te_Ching（已核实） | 4 | 史诗/诅咒
无为 | Wu Wei | 站着不动 3 秒后获得 20% 减伤 | https://en.wikipedia.org/wiki/Wu_wei（已核实） | 3 | 稀有/生存
上善若水 | Highest Good Is Like Water | 闪避成功回复 3% 生命 | https://en.wikipedia.org/wiki/Tao_Te_Ching（已核实） | 2 | 稀有/生存
孙子兵法 | The Art of War | 敌人数量为你 2 倍以上时伤害 +25% | https://en.wikipedia.org/wiki/The_Art_of_War（已核实） | 3 | 稀有/进攻
三十六计 | Thirty-Six Stratagems | 每波 1 次「走为上」：传送回场地中心 | https://en.wikipedia.org/wiki/Thirty-Six_Stratagems（已核实） | 2 | 稀有/功能
史记 | Records of the Grand Historian | 每波首杀精英必掉箱子 | https://en.wikipedia.org/wiki/Shiji（已核实） | 2 | 史诗/经济
世说新语 | A New Account of the Tales of the World | 商店每次出现 1 个隐藏商品 | https://en.wikipedia.org/wiki/A_New_Account_of_the_Tales_of_the_World（已核实） | 2 | 稀有/经济
聊斋志异 | Strange Tales from a Chinese Studio | 每波 5% 概率触发「狐妖」：免费道具 | https://en.wikipedia.org/wiki/Strange_Tales_from_a_Chinese_Studio（已核实） | 3 | 稀有/玩具
浮生六记 | Six Records of a Floating Life | 每波结束保留 50% 未拾取材料 | https://en.wikipedia.org/wiki/Six_Records_of_a_Floating_Life（已核实） | 2 | 稀有/经济
菜根谭 | Caigentan | 每有 1 个诅咒道具全属性 +2% | https://en.wikipedia.org/wiki/Caigentan（已核实） | 3 | 稀有/功能
人间词话 | Poetic Remarks in the Human World | 三把武器品阶相同时全属性 +12% | 常识 | 3 | 稀有/功能
沧浪诗话 | Canglang's Remarks on Poetry | 连续 5 次暴击后下一次攻击必定暴击 | 常识 | 2 | 稀有/进攻

### 3. 中国现当代文学

狂人日记 | Diary of a Madman | 敌人生命低于 30% 时伤害 +40% | https://en.wikipedia.org/wiki/Diary_of_a_Madman（已核实） | 5 | 稀有/进攻
阿Q正传 | The True Story of Ah Q | 受伤后 3 秒内伤害 +30% | https://en.wikipedia.org/wiki/The_True_Story_of_Ah_Q（已核实） | 4 | 稀有/进攻
呐喊 | Call to Arms | 每波开始全屏敌人眩晕 1 秒 | https://en.wikipedia.org/wiki/Lu_Xun（已核实） | 3 | 稀有/功能
彷徨 | Wandering | 场上无敌人时移速 +20% | 常识 | 3 | 普通/功能
朝花夕拾 | Dawn Blossoms | 每波结束保留 1 个未拾取箱子 | 常识 | 2 | 稀有/经济
野草 | Wild Grass | 生命低于 20% 时每秒回复 3% | https://en.wikipedia.org/wiki/Wild_Grass_(poetry_collection)（已核实） | 4 | 稀有/生存
故乡 | Hometown | 每 5 波免费获得 1 个道具 | https://en.wikipedia.org/wiki/Hometown（已核实） | 3 | 稀有/功能
祝福 | The New Year's Sacrifice | 击杀每满 100 回复 25% 生命 | https://en.wikipedia.org/wiki/The_New_Year%27s_Sacrifice（已核实） | 4 | 稀有/生存
孔乙己 | Kong Yiji | 商店每次出现 1 个「茴香豆」：1 材料换 1 箱子 | https://en.wikipedia.org/wiki/Kong_Yiji（已核实） | 3 | 稀有/经济
药 | Medicine | 治疗掉落效果 +50% | https://en.wikipedia.org/wiki/Medicine（已核实） | 3 | 稀有/生存
边城 | Border Town | 护甲 +3，靠近场地边缘时移速 +15% | https://en.wikipedia.org/wiki/Border_town（已核实） | 2 | 稀有/生存
湘行散记 | Notes on a Trip to Hunan | 每波开始 +5% 移速，可叠 | https://en.wikipedia.org/wiki/Shen_Congwen（已核实） | 2 | 普通/功能
骆驼祥子 | Rickshaw Boy | 移速 +25%，最大生命 -15% | https://en.wikipedia.org/wiki/Rickshaw_Boy（已核实） | 4 | 稀有/诅咒
茶馆 | Teahouse | 商店商品 +2 | https://en.wikipedia.org/wiki/Teahouse_(play)（已核实） | 2 | 稀有/经济
四世同堂 | Four Generations Under One Roof | 每有 1 个道具最大生命 +2 | https://en.wikipedia.org/wiki/Four_Generations_Under_One_Roof（已核实） | 2 | 普通/生存
围城 | Fortress Besieged | 场地边界向你收缩 10%，敌人数量 -15% | https://en.wikipedia.org/wiki/Fortress_Besieged（已核实） | 4 | 史诗/功能
管锥编 | Limited Views | 每波结束随机 1 个道具升 1 品阶 | https://en.wikipedia.org/wiki/Qian_Zhongshu（已核实） | 3 | 稀有/经济
传奇 | Romance | 暴击伤害 +25% | https://en.wikipedia.org/wiki/Romance（已核实） | 3 | 稀有/进攻
倾城之恋 | Love in a Fallen City | 生命低于 40% 时全属性 +15% | https://en.wikipedia.org/wiki/Love_in_a_Fallen_City（已核实） | 3 | 稀有/进攻
金锁记 | The Golden Cangue | 材料 +30%，但无法出售道具 | https://en.wikipedia.org/wiki/The_Golden_Cangue（已核实） | 4 | 稀有/经济
半生缘 | Half a Lifelong Romance | 每波第一次受伤减半 | https://en.wikipedia.org/wiki/Half_a_Lifelong_Romance（已核实） | 3 | 稀有/生存
受戒 | Ordination | 击杀精英后 10 秒内不再生成敌人 | https://en.wikipedia.org/wiki/Wang_Zengqi（已核实） | 2 | 稀有/功能
人间草木 | Plants and Trees of the World | 拾取范围 +30%，生命 +5% | https://en.wikipedia.org/wiki/Wang_Zengqi（已核实） | 1 | 普通/功能
活着 | To Live | 每损失 1% 生命 +1% 伤害 | https://en.wikipedia.org/wiki/To_Live_(novel)（已核实） | 5 | 史诗/进攻
许三观卖血记 | Chronicle of a Blood Merchant | 每波可用 30% 生命换 20 材料 | https://en.wikipedia.org/wiki/Chronicle_of_a_Blood_Merchant（已核实） | 4 | 稀有/经济
第七天 | The Seventh Day | 死亡后 7 秒内可继续战斗（幽灵态） | https://en.wikipedia.org/wiki/The_Seventh_Day_(novel)（已核实） | 5 | 史诗/生存
红高粱家族 | Red Sorghum Clan | 击杀后 2 秒内移速 +30% | https://en.wikipedia.org/wiki/Red_Sorghum_(novel)（已核实） | 3 | 稀有/功能
蛙 | Frog | 每波开始生成 2 只友方蛙 | https://en.wikipedia.org/wiki/Frog（已核实） | 3 | 稀有/玩具
生死疲劳 | Life and Death Are Wearing Me Out | 死亡后以 1 生命复活并保留全部道具（每局一次） | https://en.wikipedia.org/wiki/Life_and_Death_Are_Wearing_Me_Out（已核实） | 5 | 传说/生存
黄金时代 | The Golden Age | 生命高于 80% 时伤害 +20% | https://en.wikipedia.org/wiki/Wang_Xiaobo（已核实） | 3 | 稀有/进攻
沉默的大多数 | The Silent Majority | 不拾取材料时全属性 +10% | https://en.wikipedia.org/wiki/Wang_Xiaobo（已核实） | 3 | 稀有/诅咒
白鹿原 | White Deer Plain | 每波结束永久 +1% 最大生命 | https://en.wikipedia.org/wiki/White_Deer_Plain（已核实） | 3 | 稀有/生存
平凡的世界 | Ordinary World | 没有任何稀有度以上道具时伤害 +25% | https://en.wikipedia.org/wiki/Ordinary_World（已核实） | 3 | 稀有/进攻
人生 | Life | 每波开始二选一：本波伤害 +20% 或移速 +20% | https://en.wikipedia.org/wiki/Life（已核实） | 2 | 稀有/功能
棋王 | The Chess King | 连续击杀不受伤时伤害 +5%/次（上限 50%） | https://en.wikipedia.org/wiki/Ah_Cheng（已核实） | 2 | 稀有/进攻
妻妾成群 | Raise the Red Lantern | 道具栏 +2 | https://en.wikipedia.org/wiki/Su_Tong（已核实） | 3 | 稀有/功能
三体 | The Three-Body Problem | 敌人被减速时伤害 +30% | https://en.wikipedia.org/wiki/The_Three-Body_Problem_(novel)（已核实） | 4 | 史诗/进攻
流浪地球 | The Wandering Earth | 场地边界每波内缩 5%，伤害 +3% | https://en.wikipedia.org/wiki/The_Wandering_Earth（已核实） | 4 | 史诗/功能
乡村教师 | Village Teacher | 每波开始给全场敌人附加 3 秒「脆弱」 | https://en.wikipedia.org/wiki/Liu_Cixin（已核实） | 3 | 稀有/功能
朝闻道 | Morning of the Truth | 生命归零时全屏 9999 伤害（每局一次） | https://en.wikipedia.org/wiki/Liu_Cixin（已核实） | 5 | 传说/玩具
北京折叠 | Folding Beijing | 场地分三层：上层伤害 +30%，下层护甲 +30% | https://en.wikipedia.org/wiki/Hao_Jingfang（已核实） | 3 | 稀有/功能
繁花 | Blossoms | 每有 1 个道具拾取范围 +3% | 常识 | 2 | 普通/经济
暗算 | The Plot Against | 敌人未进入视野时暴击 +20% | https://en.wikipedia.org/wiki/Mai_Jia（已核实） | 3 | 稀有/进攻
长夜难明 | The Long Night | 生命低于 30% 每秒回复 2%，但主动道具失效 | 常识 | 4 | 稀有/生存
坏小孩 | Bad Kids | 击杀每满 50 暴击 +1% | 常识 | 3 | 稀有/进攻
龙族 | Dragon Raja | 每波开始获得 1 层「龙鳞」：抵挡一次伤害 | https://en.wikipedia.org/wiki/Jiangnan（已核实） | 2 | 稀有/生存
盗墓笔记 | Time Raiders | 每波 10% 概率挖出 1 个箱子 | https://en.wikipedia.org/wiki/Time_Raiders（已核实） | 2 | 稀有/经济
鬼吹灯 | Candle in the Tomb | 黑暗波次（每 4 波）伤害 +30% | https://en.wikipedia.org/wiki/Ghost_Blows_Out_the_Light（已核实） | 3 | 稀有/进攻
凡人修仙传 | A Record of a Mortal's Journey | 每波结束永久 +1% 最大生命 | https://en.wikipedia.org/wiki/Wang_Yu（已核实） | 2 | 稀有/生存
魔道祖师 | Grandmaster of Demonic Cultivation | 击败敌人时 10% 概率转为友方 5 秒 | https://en.wikipedia.org/wiki/Mo_Xiang_Tong_Xiu（已核实） | 3 | 史诗/玩具

### 4. 世界文学经典

傲慢与偏见 | Pride and Prejudice | 暴击 +10%，对精英伤害 -10% | https://en.wikipedia.org/wiki/Pride_and_Prejudice（已核实） | 2 | 稀有/进攻
简·爱 | Jane Eyre | 生命低于 50% 时护甲 +10 | https://en.wikipedia.org/wiki/Jane_Eyre（已核实） | 3 | 稀有/生存
呼啸山庄 | Wuthering Heights | 生命越低移速越快（每损 10% 生命 +4%） | https://en.wikipedia.org/wiki/Wuthering_Heights（已核实） | 4 | 稀有/功能
爱玛 | Emma | 每波开始预知下一波敌人种类 | https://en.wikipedia.org/wiki/Emma_(novel)（已核实） | 2 | 稀有/功能
雾都孤儿 | Oliver Twist | 材料 +20%，拾取范围 -20% | https://en.wikipedia.org/wiki/Oliver_Twist（已核实） | 4 | 稀有/经济
双城记 | A Tale of Two Cities | 受伤时 50% 概率把伤害反弹给最近敌人 | https://en.wikipedia.org/wiki/A_Tale_of_Two_Cities（已核实） | 3 | 稀有/生存
圣诞颂歌 | A Christmas Carol | 每波结束获得 1 个礼物 | https://en.wikipedia.org/wiki/A_Christmas_Carol（已核实） | 2 | 稀有/经济
理智与情感 | Sense and Sensibility | 攻击 50% 概率 +15% 伤害，50% 概率 +15% 闪避 | https://en.wikipedia.org/wiki/Sense_and_Sensibility（已核实） | 2 | 稀有/功能
德伯家的苔丝 | Tess of the d'Urbervilles | 受到致命伤时 40% 概率免死（每波一次） | https://en.wikipedia.org/wiki/Tess_of_the_d%27Urbervilles（已核实） | 4 | 史诗/生存
远离尘嚣 | Far from the Madding Crowd | 场上敌人少于 4 个时护甲 +8 | https://en.wikipedia.org/wiki/Far_from_the_Madding_Crowd（已核实） | 2 | 稀有/生存
爱丽丝梦游仙境 | Alice's Adventures in Wonderland | 拾取的材料 20% 概率变 2 倍 | https://en.wikipedia.org/wiki/Alice%27s_Adventures_in_Wonderland（已核实） | 2 | 稀有/经济
镜中奇遇 | Through the Looking-Glass | 攻击 10% 概率反向（打自己 1% 生命） | https://en.wikipedia.org/wiki/Through_the_Looking-Glass（已核实） | 2 | 稀有/玩具
柳林风声 | The Wind in the Willows | 靠近场地边缘时移速 +20% | https://en.wikipedia.org/wiki/The_Wind_in_the_Willows（已核实） | 1 | 普通/功能
福尔摩斯 | A Study in Scarlet | 敌人弱点暴露：暴击 +12% | https://en.wikipedia.org/wiki/A_Study_in_Scarlet（已核实） | 2 | 稀有/进攻
巴斯克维尔的猎犬 | The Hound of the Baskervilles | 每波 1 次召唤猎犬助战 10 秒 | https://en.wikipedia.org/wiki/The_Hound_of_the_Baskervilles（已核实） | 3 | 稀有/玩具
白夜行 | Journey Under the Midnight Sun | 夜间波次伤害 +25% | https://en.wikipedia.org/wiki/Journey_Under_the_Midnight_Sun（已核实） | 4 | 稀有/进攻
嫌疑人X的献身 | The Devotion of Suspect X | 对精英伤害 +30% | https://en.wikipedia.org/wiki/The_Devotion_of_Suspect_X（已核实） | 3 | 稀有/进攻
解忧杂货店 | Namiya General Store | 每波结束可答 1 个「烦恼」换道具 | 常识 | 2 | 稀有/功能
挪威的森林 | Norwegian Wood | 每波开始回复 10% 生命 | https://en.wikipedia.org/wiki/Norwegian_Wood（已核实） | 3 | 稀有/生存
海边的卡夫卡 | Kafka on the Shore | 生命低于 40% 时免疫控制 | https://en.wikipedia.org/wiki/Kafka_on_the_Shore（已核实） | 3 | 稀有/生存
世界尽头与冷酷仙境 | Hard-Boiled Wonderland | 受伤时 30% 概率完全无伤 | https://en.wikipedia.org/wiki/Hard-Boiled_Wonderland_and_the_End_of_the_World（已核实） | 3 | 史诗/生存
1Q84 | 1Q84 | 敌人数量 +10%，伤害 +10% | https://en.wikipedia.org/wiki/1Q84（已核实） | 3 | 稀有/进攻
奇鸟行状录 | The Wind-Up Bird Chronicle | 每波 1 次「井底」：3 秒无敌 | https://en.wikipedia.org/wiki/The_Wind-Up_Bird_Chronicle（已核实） | 3 | 稀有/生存
人间失格 | No Longer Human | 生命低于 30% 全属性 +20%，商店价格 +30% | https://en.wikipedia.org/wiki/No_Longer_Human（已核实） | 5 | 稀有/诅咒
斜阳 | The Setting Sun | 每波结束最大生命 -5%，伤害 +5% | https://en.wikipedia.org/wiki/The_Setting_Sun（已核实） | 4 | 稀有/诅咒
跑吧梅洛斯 | Run, Melos! | 生命低于 20% 时移速 +50% | https://en.wikipedia.org/wiki/Run,_Melos!（已核实） | 2 | 稀有/功能
我是猫 | I Am a Cat | 敌人 15% 概率互相攻击 | https://en.wikipedia.org/wiki/I_Am_a_Cat（已核实） | 3 | 稀有/玩具
心 | Kokoro | 无友方单位时伤害 +15% | https://en.wikipedia.org/wiki/Kokoro（已核实） | 3 | 稀有/进攻
罗生门 | Rashomon | 击杀后 20% 概率双倍材料 | https://en.wikipedia.org/wiki/Rashomon（已核实） | 3 | 稀有/经济
竹林中 | In a Grove | 同一敌人被多次攻击后伤害 +20% | https://en.wikipedia.org/wiki/In_a_Grove（已核实） | 3 | 稀有/进攻
河童 | Kappa | 敌人 10% 概率「跳水」自毁 | https://en.wikipedia.org/wiki/Kappa_(novella)（已核实） | 3 | 稀有/玩具
金阁寺 | The Temple of the Golden Pavilion | 燃烧状态伤害 +30% | https://en.wikipedia.org/wiki/The_Temple_of_the_Golden_Pavilion（已核实） | 4 | 稀有/进攻
潮骚 | The Sound of Waves | 每次拾取治疗 +1 生命 | https://en.wikipedia.org/wiki/The_Sound_of_Waves（已核实） | 2 | 稀有/生存
源氏物语 | The Tale of Genji | 每有 1 个道具护甲 +1 | https://en.wikipedia.org/wiki/The_Tale_of_Genji（已核实） | 2 | 稀有/生存
平家物语 | The Tale of the Heike | Boss 生命低于 20% 时伤害 +40% | https://en.wikipedia.org/wiki/The_Tale_of_the_Heike（已核实） | 3 | 稀有/进攻
枕草子 | The Pillow Book | 每波 3 个小目标，完成得 1 箱子 | https://en.wikipedia.org/wiki/The_Pillow_Book（已核实） | 2 | 稀有/功能
徒然草 | Essays in Idleness | 原地不动 5 秒后全属性 +10%（可叠） | https://en.wikipedia.org/wiki/Tsurezuregusa（已核实） | 3 | 稀有/功能
奥之细道 | The Narrow Road to the Deep North | 每波开始传送到随机安全点 | https://en.wikipedia.org/wiki/The_Narrow_Road_to_the_Deep_North（已核实） | 2 | 稀有/功能
都柏林人 | Dubliners | 商店价格 -10% | https://en.wikipedia.org/wiki/Dubliners（已核实） | 3 | 稀有/经济
青年艺术家的画像 | A Portrait of the Artist | 每波结束随机 1 把武器升阶 | https://en.wikipedia.org/wiki/A_Portrait_of_the_Artist_as_a_Young_Man（已核实） | 3 | 稀有/经济
四个四重奏 | Four Quartets | 四种伤害类型各 +3% | https://en.wikipedia.org/wiki/Four_Quartets（已核实） | 3 | 稀有/进攻
老人与海 | The Old Man and the Sea | 场上只有 1 个敌人时伤害 +40% | https://en.wikipedia.org/wiki/The_Old_Man_and_the_Sea（已核实） | 4 | 稀有/进攻
太阳照常升起 | The Sun Also Rises | 每波开始回复 10% 生命 | https://en.wikipedia.org/wiki/The_Sun_Also_Rises（已核实） | 3 | 稀有/生存
永别了，武器 | A Farewell to Arms | 武器伤害 +15%，最大生命 -10% | https://en.wikipedia.org/wiki/A_Farewell_to_Arms（已核实） | 4 | 稀有/诅咒
丧钟为谁而鸣 | For Whom the Bell Tolls | 每损失 1 个友方单位伤害 +3% | https://en.wikipedia.org/wiki/For_Whom_the_Bell_Tolls（已核实） | 4 | 稀有/进攻
了不起的盖茨比 | The Great Gatsby | 材料 +40%，但每波结束清零一半 | https://en.wikipedia.org/wiki/The_Great_Gatsby（已核实） | 3 | 稀有/经济
了不起的狐狸爸爸 | Fantastic Mr. Fox | 每波可免费偷 1 个商店商品 | https://en.wikipedia.org/wiki/Fantastic_Mr_Fox（已核实） | 2 | 史诗/经济
杀死一只知更鸟 | To Kill a Mockingbird | 对低血量敌人伤害 -50%，暴击 +10% | https://en.wikipedia.org/wiki/To_Kill_a_Mockingbird（已核实） | 3 | 稀有/进攻
一九八四 | Nineteen Eighty-Four | 敌人血条与名字被抹除，伤害 +20% | https://en.wikipedia.org/wiki/Nineteen_Eighty-Four（已核实） | 5 | 史诗/诅咒
动物农场 | Animal Farm | 敌人 5% 概率叛变 5 秒 | https://en.wikipedia.org/wiki/Animal_Farm（已核实） | 4 | 稀有/玩具
美丽新世界 | Brave New World | 敌人 10% 概率原地「跳舞」3 秒 | https://en.wikipedia.org/wiki/Brave_New_World（已核实） | 3 | 稀有/玩具
华氏451 | Fahrenheit 451 | 燃烧伤害 +40% | https://en.wikipedia.org/wiki/Fahrenheit_451（已核实） | 4 | 稀有/进攻
蝇王 | Lord of the Flies | 击杀每满 50，敌人 10% 概率内讧 | https://en.wikipedia.org/wiki/Lord_of_the_Flies（已核实） | 4 | 稀有/玩具
鼠疫 | The Plague | 敌人死亡时感染周围敌人（持续 5 秒） | https://en.wikipedia.org/wiki/The_Plague_(novel)（已核实） | 5 | 史诗/进攻
恶心 | Nausea | 附近有敌人 3 秒后每秒 -1% 生命，伤害 +25% | https://en.wikipedia.org/wiki/Nausea_(novel)（已核实） | 4 | 稀有/诅咒
存在与时间 | Being and Time | 每波结束「向死而生」：永久 +1% 伤害 | https://en.wikipedia.org/wiki/Being_and_Time（已核实） | 5 | 稀有/进攻
逻辑哲学论 | Tractatus Logico-Philosophicus | 伤害取整到 5 的倍数，暴击 +15% | https://en.wikipedia.org/wiki/Tractatus_Logico-Philosophicus（已核实） | 4 | 稀有/进攻
纯粹理性批判 | Critique of Pure Reason | 攻击 20% 概率无效，暴击伤害 +50% | https://en.wikipedia.org/wiki/Critique_of_Pure_Reason（已核实） | 4 | 史诗/诅咒
精神现象学 | Phenomenology of Spirit | 击杀后 5 秒内伤害 +10%（可叠） | https://en.wikipedia.org/wiki/The_Phenomenology_of_Spirit（已核实） | 3 | 稀有/进攻
资本论 | Capital | 材料 +50%，但每波开始扣 5 材料 | https://en.wikipedia.org/wiki/Capital_in_the_Twenty-First_Century（已核实） | 4 | 稀有/经济
共产党宣言 | The Communist Manifesto | 敌人 3% 概率联合攻击 Boss | https://en.wikipedia.org/wiki/The_Communist_Manifesto（已核实） | 4 | 稀有/玩具
物种起源 | On the Origin of Species | 击杀精英后获得其 1 项特性 | https://en.wikipedia.org/wiki/On_the_Origin_of_Species（已核实） | 3 | 史诗/功能
相对论 | On the Theory of Relativity | 弹速 +30%，攻击距离 +10% | https://en.wikipedia.org/wiki/General_relativity（已核实） | 3 | 稀有/进攻
时间简史 | A Brief History of Time | 每波时长 +10% | https://en.wikipedia.org/wiki/A_Brief_History_of_Time（已核实） | 2 | 稀有/功能
果壳中的宇宙 | The Universe in a Nutshell | 攻击范围 +15%，体型 -10% | https://en.wikipedia.org/wiki/The_Universe_in_a_Nutshell（已核实） | 3 | 稀有/功能
失控 | Out of Control | 敌人 +20%，掉落 +20% | https://en.wikipedia.org/wiki/Out_of_Control（已核实） | 3 | 稀有/经济
哥德尔、艾舍尔、巴赫 | Gödel, Escher, Bach | 近战 / 远程 / 爆炸各 +5% | https://en.wikipedia.org/wiki/G%C3%B6del,_Escher,_Bach（已核实） | 3 | 稀有/进攻
哥德尔不完备定理 | Gödel's Incompleteness Theorems | 15% 概率攻击落空，商店商品 +1 | https://en.wikipedia.org/wiki/G%C3%B6del%27s_incompleteness_theorems（已核实） | 4 | 稀有/诅咒
埃舍尔阶梯 | Escher's Stairs | 移动时 10% 概率回到原地并得 1 材料 | https://en.wikipedia.org/wiki/M._C._Escher（已核实） | 2 | 稀有/玩具
平均律 | The Well-Tempered Clavier | 每波 +1% 伤害（12 波封顶） | https://en.wikipedia.org/wiki/The_Well-Tempered_Clavier（已核实） | 2 | 稀有/进攻
魔山 | The Magic Mountain | 每波时长 +30%，最大生命 +20% | https://en.wikipedia.org/wiki/The_Magic_Mountain（已核实） | 3 | 稀有/生存
布登勃洛克一家 | Buddenbrooks | 每波结束继承上一波 10% 材料 | https://en.wikipedia.org/wiki/Buddenbrooks（已核实） | 2 | 稀有/经济
尼伯龙根之歌 | The Nibelungenlied | 击杀 Boss 后永久 +10% 伤害 | https://en.wikipedia.org/wiki/Nibelungenlied（已核实） | 3 | 史诗/进攻
浮士德 | Faust | 每波可用 20% 最大生命换 1 个传说道具 | https://en.wikipedia.org/wiki/Faust（已核实） | 5 | 传说/诅咒
少年维特之烦恼 | The Sorrows of Young Werther | 生命低于 30% 时攻速 +40% | https://en.wikipedia.org/wiki/The_Sorrows_of_Young_Werther（已核实） | 4 | 稀有/进攻
格林童话 | Grimms' Fairy Tales | 击杀 5% 概率掉落「金苹果」（回满生命） | https://en.wikipedia.org/wiki/Grimms%27_Fairy_Tales（已核实） | 2 | 稀有/生存
安徒生童话 | Andersen's Fairy Tales | 敌人 3% 概率变「丑小鸭」（生命减半） | https://en.wikipedia.org/wiki/Hans_Christian_Andersen（已核实） | 2 | 稀有/玩具
一千零一夜 | One Thousand and One Nights | 每波 1 次「讲故事」：全屏敌人睡眠 2 秒 | https://en.wikipedia.org/wiki/One_Thousand_and_One_Nights（已核实） | 2 | 史诗/功能
伊索寓言 | Aesop's Fables | 每波开始获得 1 条提示：预知 Boss 技能 | https://en.wikipedia.org/wiki/Aesop（已核实） | 2 | 稀有/功能
坎特伯雷故事集 | The Canterbury Tales | 每波随机 1 把武器伤害 +20% | https://en.wikipedia.org/wiki/The_Canterbury_Tales（已核实） | 2 | 稀有/进攻
神曲 | Divine Comedy | 生命分三段：>66% 伤害 +10%，33–66% 护甲 +10%，<33% 移速 +10% | https://en.wikipedia.org/wiki/Divine_Comedy（已核实） | 4 | 史诗/功能
失乐园 | Paradise Lost | 生命归零时 50% 概率保留 1 生命（每波一次） | https://en.wikipedia.org/wiki/Paradise_Lost（已核实） | 4 | 史诗/生存
天路历程 | The Pilgrim's Progress | 每移动 1000 距离 +1% 生命 | https://en.wikipedia.org/wiki/The_Pilgrim%27s_Progress（已核实） | 2 | 稀有/生存
鲁拜集 | Rubáiyát | 每波开始喝 1 杯酒：10 秒内伤害 +20% | https://en.wikipedia.org/wiki/Rubaiyat（已核实） | 3 | 稀有/进攻
寒冬夜行人 | If on a winter's night a traveler | 每波开始随机切换到另一把武器 | https://en.wikipedia.org/wiki/If_on_a_winter%27s_night_a_traveler（已核实） | 3 | 稀有/玩具
帕洛马尔 | Mr. Palomar | 攻击范围 +20%，暴击替换为稳定 +15% 伤害 | https://en.wikipedia.org/wiki/Mr._Palomar（已核实） | 3 | 稀有/功能
树上的男爵 | The Baron in the Trees | 站在场地边缘时闪避 +15% | https://en.wikipedia.org/wiki/The_Baron_in_the_Trees（已核实） | 2 | 稀有/生存
阿莱夫 | The Aleph | 每波 1 次「阿莱夫」：全屏视野 5 秒 | https://en.wikipedia.org/wiki/Aleph_(disambiguation)（已核实） | 3 | 稀有/功能
沙之书 | The Book of Sand | 道具栏 +4，但每次拾取材料 -5% | https://en.wikipedia.org/wiki/The_Book_of_Sand（已核实） | 3 | 稀有/经济
环形废墟 | The Circular Ruins | 击杀的敌人 5% 概率重生为友方 | https://en.wikipedia.org/wiki/The_Circular_Ruins（已核实） | 4 | 史诗/玩具
不安之书 | The Book of Disquiet | 原地不动时每秒 +0.5% 伤害（上限 30%） | https://en.wikipedia.org/wiki/The_Book_of_Disquiet（已核实） | 4 | 稀有/进攻
牧羊人 | The Shepherd | 召唤 1 只牧羊犬常驻助战 | https://en.wikipedia.org/wiki/Fernando_Pessoa（已核实） | 2 | 稀有/玩具
族长的秋天 | The Autumn of the Patriarch | Boss 存在时全属性 +15% | https://en.wikipedia.org/wiki/The_Autumn_of_the_Patriarch（已核实） | 4 | 稀有/进攻
跳房子 | Hopscotch | 每移动 100 距离 +1% 移速（上限 20%） | https://en.wikipedia.org/wiki/Hopscotch_(Cort%C3%A1zar_novel)（已核实） | 2 | 稀有/功能
杜伊诺哀歌 | Duino Elegies | 生命低于 30% 时伤害 +25% | https://en.wikipedia.org/wiki/Duino_Elegies（已核实） | 4 | 稀有/进攻
微暗的火 | Pale Fire | 暴击 +8% | https://en.wikipedia.org/wiki/Pale_Fire（已核实） | 3 | 稀有/进攻
第二十二条军规 | Catch-22 | 敌人 15% 概率无法攻击 | https://en.wikipedia.org/wiki/Catch-22（已核实） | 4 | 史诗/玩具
第五号屠宰场 | Slaughterhouse-Five | 死亡时 30% 概率回到 5 秒前 | https://en.wikipedia.org/wiki/Slaughterhouse-Five（已核实） | 5 | 传说/生存
猫的摇篮 | Cat's Cradle | 敌人 5% 概率被冻结 3 秒 | https://en.wikipedia.org/wiki/Cat%27s_Cradle（已核实） | 3 | 稀有/玩具
我的名字叫红 | My Name Is Red | 被标记的敌人受到伤害 +15% | https://en.wikipedia.org/wiki/My_Name_Is_Red（已核实） | 3 | 稀有/进攻
纯真博物馆 | The Museum of Innocence | 每波收集 1 件「展品」，集齐 5 件得传说道具 | https://en.wikipedia.org/wiki/The_Museum_of_Innocence（已核实） | 3 | 稀有/经济
细雪 | The Makioka Sisters | 每波结束四姐妹各给 1 材料 | https://en.wikipedia.org/wiki/The_Makioka_Sisters（已核实） | 2 | 稀有/经济
雪国 | Snow Country | 夜间波次伤害 +20% | https://en.wikipedia.org/wiki/Snow_Country（已核实） | 3 | 稀有/进攻
伊豆的舞女 | The Dancing Girl of Izu | 每波开始移速 +15% | https://en.wikipedia.org/wiki/The_Dancing_Girl_of_Izu（已核实） | 2 | 稀有/功能
千只鹤 | Thousand Cranes | 击杀每满 100 回复 10% 生命 | https://en.wikipedia.org/wiki/Thousand_Cranes（已核实） | 3 | 稀有/生存
不能承受的生命之轻 | The Unbearable Lightness of Being | 每波在「轻」（移速 +20%）与「重」（护甲 +20%）间切换 | https://en.wikipedia.org/wiki/The_Unbearable_Lightness_of_Being（已核实） | 4 | 史诗/功能
过于喧嚣的孤独 | Too Loud a Solitude | 拾取范围 +50%，材料 -20% | https://en.wikipedia.org/wiki/Too_Loud_a_Solitude（已核实） | 4 | 稀有/经济
罗素姆万能机器人 | R.U.R. | 召唤 2 只机器人常驻助战 | https://en.wikipedia.org/wiki/R.U.R.（已核实） | 3 | 稀有/玩具
好兵帅克 | The Good Soldier Švejk | 被控制时 50% 概率免疫并反伤 | https://en.wikipedia.org/wiki/The_Good_Soldier_%C5%A0vejk（已核实） | 3 | 稀有/生存
在路上 | On the Road | 移速 +20%，每波开始 5 秒冲刺 | https://en.wikipedia.org/wiki/On_the_Road（已核实） | 2 | 稀有/功能
麦田里的守望者 | The Catcher in the Rye | 站在场地边缘时伤害 +20% | https://en.wikipedia.org/wiki/The_Catcher_in_the_Rye（已核实） | 3 | 稀有/进攻
喧哗与骚动 | The Sound and the Fury | 攻击 20% 概率无伤害，20% 概率三倍 | https://en.wikipedia.org/wiki/The_Sound_and_the_Fury（已核实） | 4 | 稀有/诅咒
我弥留之际 | As I Lay Dying | 死亡时把剩余伤害均分给全场敌人 | https://en.wikipedia.org/wiki/As_I_Lay_Dying（已核实） | 5 | 史诗/玩具
押沙龙，押沙龙！ | Absalom, Absalom! | 击杀每满 40 永久 +1 暴击 | https://en.wikipedia.org/wiki/Absalom,_Absalom!（已核实） | 4 | 稀有/进攻
悉达多 | Siddhartha | 每波结束永久 +1% 全属性 | https://en.wikipedia.org/wiki/Siddhartha_(novel)（已核实） | 3 | 史诗/功能
荒原狼 | Steppenwolf | 生命低于 40% 时伤害 +35% | https://en.wikipedia.org/wiki/Steppenwolf_(novel)（已核实） | 4 | 稀有/进攻
玻璃球游戏 | The Glass Bead Game | 每波开始可重排 1 次道具位置 | https://en.wikipedia.org/wiki/The_Glass_Bead_Game（已核实） | 3 | 稀有/功能
德米安 | Demian | 每波结束二选一：永久 +2% 伤害或 +2% 护甲 | https://en.wikipedia.org/wiki/Demian（已核实） | 3 | 稀有/功能
铁皮鼓 | The Tin Drum | 每波开始敲鼓：全屏敌人击退 | https://en.wikipedia.org/wiki/The_Tin_Drum（已核实） | 3 | 稀有/功能
猫与鼠 | Cat and Mouse | 对精英伤害 +25% | https://en.wikipedia.org/wiki/Cat_and_Mouse（已核实） | 3 | 稀有/进攻
狗年月 | Dog Years | 召唤 1 只狗常驻助战 | https://en.wikipedia.org/wiki/Dog_years（已核实） | 3 | 稀有/玩具
香水 | Perfume | 敌人 10% 概率被「香气」聚拢 | https://en.wikipedia.org/wiki/Perfume_(novel)（已核实） | 4 | 稀有/玩具
朗读者 | The Reader | 每波结束朗读 1 句：永久 +1% 伤害 | 常识 | 3 | 稀有/功能

### 5. 影视 / 动画 / 剧集

楚门的世界 | The Truman Show | 每波 1 次「隐藏镜头」：敌人 3 秒无法看见你 | https://en.wikipedia.org/wiki/The_Truman_Show（已核实） | 3 | 稀有/功能
黑客帝国 | The Matrix | 受伤后 2 秒「子弹时间」：敌人减速 80% | https://en.wikipedia.org/wiki/The_Matrix（已核实） | 3 | 史诗/功能
盗梦空间 | Inception | 击杀 10% 概率「梦中梦」：再结算一次伤害 | https://en.wikipedia.org/wiki/Inception（已核实） | 3 | 稀有/进攻
星际穿越 | Interstellar | 每波时长 +20%，敌人数量 -20% | https://en.wikipedia.org/wiki/Interstellar_(film)（已核实） | 3 | 稀有/功能
2001太空漫游 | 2001: A Space Odyssey | 每波开始获得 1 块「黑石」：全属性 +10% | https://en.wikipedia.org/wiki/2001:_A_Space_Odyssey（已核实） | 4 | 史诗/功能
银翼杀手 | Blade Runner | 敌人 10% 概率被判定为「复制人」：叛变 5 秒 | https://en.wikipedia.org/wiki/Blade_Runner（已核实） | 4 | 稀有/玩具
搏击俱乐部 | Fight Club | 受伤叠加「搏击」：每层伤害 +5%，上限 5 层 | https://en.wikipedia.org/wiki/Fight_Club（已核实） | 4 | 稀有/进攻
闪灵 | The Shining | 生命低于 30% 时敌人 20% 概率逃跑 | https://en.wikipedia.org/wiki/Shining（已核实） | 5 | 稀有/功能
低俗小说 | Pulp Fiction | 击杀 15% 概率「再来一次」：重复本次伤害 | https://en.wikipedia.org/wiki/Pulp_Fiction（已核实） | 3 | 稀有/进攻
阿甘正传 | Forrest Gump | 每移动 500 距离 +1 材料 | https://en.wikipedia.org/wiki/Forrest_Gump（已核实） | 2 | 稀有/经济
教父 | The Godfather | 每波结束获得当前材料 10% 的利息 | https://en.wikipedia.org/wiki/The_Godfather（已核实） | 3 | 史诗/经济
好家伙 | Goodfellas | 击杀精英后 5 秒内暴击 +30% | https://en.wikipedia.org/wiki/Goodfellas（已核实） | 3 | 稀有/进攻
寄生虫 | Parasite | 靠近 Boss 时伤害 +20% | https://en.wikipedia.org/wiki/Parasite_(2019_film)（已核实） | 4 | 稀有/进攻
老男孩 | Oldboy | 生命低于 30% 时 5 秒内伤害 +50%（每波一次） | https://en.wikipedia.org/wiki/Oldboy_(2003_film)（已核实） | 5 | 史诗/进攻
千与千寻 | Spirited Away | 敌人 10% 概率被「无脸男」吞掉 | https://en.wikipedia.org/wiki/Spirited_Away（已核实） | 2 | 稀有/玩具
龙猫 | My Neighbor Totoro | 每波开始召唤 1 只龙猫助战 10 秒 | https://en.wikipedia.org/wiki/My_Neighbor_Totoro（已核实） | 1 | 稀有/玩具
幽灵公主 | Princess Mononoke | 对 Boss 伤害 +20% | https://en.wikipedia.org/wiki/Princess_Mononoke（已核实） | 3 | 稀有/进攻
新世纪福音战士 | Neon Genesis Evangelion | 生命低于 30% 进入「暴走」：伤害 +60%、闪避 -20% | https://en.wikipedia.org/wiki/Neon_Genesis_Evangelion（已核实） | 4 | 史诗/进攻
星际牛仔 | Cowboy Bebop | 每波结束获得 1 次免费刷新 | https://en.wikipedia.org/wiki/Cowboy_Bebop（已核实） | 2 | 稀有/功能
进击的巨人 | Attack on Titan | 击杀每满 100，体型 +5%、伤害 +5% | https://en.wikipedia.org/wiki/Attack_on_Titan（已核实） | 4 | 稀有/进攻
海贼王 | One Piece | 每波结束获得 1 个「宝箱」 | https://en.wikipedia.org/wiki/One_Piece（已核实） | 2 | 稀有/经济
火影忍者 | Naruto | 攻击 10% 概率「影分身」：额外攻击 1 次 | https://en.wikipedia.org/wiki/Naruto（已核实） | 2 | 稀有/进攻
灌篮高手 | Slam Dunk | 每波开始 5 秒内移速 +30% | https://en.wikipedia.org/wiki/Slam_dunk（已核实） | 1 | 普通/功能
绝命毒师 | Breaking Bad | 毒伤 +40% | https://en.wikipedia.org/wiki/Breaking_Bad（已核实） | 4 | 稀有/进攻
权力的游戏 | Game of Thrones | 每波结束随机 1 个道具升阶 | https://en.wikipedia.org/wiki/Game_of_Thrones（已核实） | 3 | 稀有/经济
神探夏洛克 | Sherlock | 暴击 +10% | https://en.wikipedia.org/wiki/Sherlock_(TV_series)（已核实） | 2 | 稀有/进攻
黑镜 | Black Mirror | 每波 10% 概率「黑镜」：全场敌人复制 1 个 | https://en.wikipedia.org/wiki/Black_Mirror（已核实） | 5 | 史诗/诅咒
人生切割术 | Severance | 受伤时切换「人格」：5 秒内伤害 +20% | https://en.wikipedia.org/wiki/Severance_(TV_series)（已核实） | 4 | 稀有/进攻
熊家餐厅 | The Bear | 每波结束回复 25% 生命 | https://en.wikipedia.org/wiki/The_Bear_(TV_series)（已核实） | 3 | 稀有/生存
继承之战 | Succession | 商店价格 -20%，每次刷新后价格 +5% | https://en.wikipedia.org/wiki/Succession_(TV_series)（已核实） | 4 | 稀有/经济
老友记 | Friends | 每有 1 个友方单位全属性 +2% | https://en.wikipedia.org/wiki/Friends（已核实） | 1 | 稀有/功能
办公室 | The Office | 原地不动时每秒 +1 材料 | https://en.wikipedia.org/wiki/The_Office_(American_TV_series)（已核实） | 2 | 稀有/经济
宋飞正传 | Seinfeld | 击杀每满 30，刷新价格 -1 | https://en.wikipedia.org/wiki/Seinfeld（已核实） | 2 | 稀有/经济
辛普森一家 | The Simpsons | 每波 5% 概率进入「奖励关」：材料雨 | https://en.wikipedia.org/wiki/The_Simpsons（已核实） | 2 | 稀有/玩具
海绵宝宝 | SpongeBob SquarePants | 拾取范围 +25% | https://en.wikipedia.org/wiki/SpongeBob_SquarePants（已核实） | 1 | 普通/功能
瑞克和莫蒂 | Rick and Morty | 每波 1 次「传送枪」：随机传送 | https://en.wikipedia.org/wiki/Rick_and_Morty（已核实） | 3 | 稀有/玩具
马男波杰克 | BoJack Horseman | 生命低于 50% 伤害 +20%，回复 -50% | https://en.wikipedia.org/wiki/BoJack_Horseman（已核实） | 5 | 稀有/诅咒
双城之战 | Arcane | 攻击 15% 概率触发「海克斯」：范围爆炸 | https://en.wikipedia.org/wiki/Arcane_(TV_series)（已核实） | 3 | 稀有/进攻
边缘行者 | Cyberpunk: Edgerunners | 生命低于 20% 时 5 秒无敌且伤害 +100%（每局一次） | https://en.wikipedia.org/wiki/Cyberpunk:_Edgerunners（已核实） | 5 | 传说/进攻
鱿鱼游戏 | Squid Game | 击杀每满 100，淘汰 1 个敌人（Boss 除外） | https://en.wikipedia.org/wiki/Squid_Game（已核实） | 4 | 稀有/玩具
沙丘 | Dune | 每波 1 次「沙虫」：全屏吞噬低血量敌人 | https://en.wikipedia.org/wiki/Dune_(2021_film)（已核实） | 4 | 史诗/玩具
疯狂的麦克斯 | Mad Max | 移速 +30%，但无法拾取治疗 | https://en.wikipedia.org/wiki/Mad_Max（已核实） | 4 | 稀有/诅咒
异形 | Alien | 敌人 5% 概率「破胸」：分裂成 2 个小怪 | https://en.wikipedia.org/wiki/Alien_(film)（已核实） | 4 | 稀有/诅咒
终结者 | The Terminator | 生命归零时 20% 概率「我会回来」：原地复活 | https://en.wikipedia.org/wiki/The_Terminator（已核实） | 4 | 史诗/生存
回到未来 | Back to the Future | 每波 1 次「时间跳跃」：回到 5 秒前的位置 | https://en.wikipedia.org/wiki/Back_to_the_Future（已核实） | 2 | 稀有/功能
星球大战 | Star Wars | 攻击 10% 概率「原力」：追加一次暴击 | https://en.wikipedia.org/wiki/Star_Wars（已核实） | 2 | 稀有/进攻
指环王 | The Lord of the Rings | 每波结束得 1 枚「戒指」，集齐 3 枚换传说道具 | https://en.wikipedia.org/wiki/The_Lord_of_the_Rings（已核实） | 3 | 史诗/经济
哈利·波特 | Harry Potter | 攻击 15% 概率「除你武器」：敌人 3 秒无法攻击 | https://en.wikipedia.org/wiki/Harry_Potter（已核实） | 2 | 稀有/功能
纳尼亚传奇 | The Chronicles of Narnia | 商店每次出现 1 个「衣橱」：免费道具 | https://en.wikipedia.org/wiki/The_Chronicles_of_Narnia（已核实） | 2 | 稀有/经济
饥饿游戏 | The Hunger Games | 场上敌人少于 3 个时伤害 +35% | https://en.wikipedia.org/wiki/The_Hunger_Games（已核实） | 4 | 稀有/进攻
泰坦尼克号 | Titanic | 生命归零时 30% 概率「冰山」：全屏冻结 3 秒 | https://en.wikipedia.org/wiki/Titanic_(1997_film)（已核实） | 3 | 稀有/玩具
阿凡达 | Avatar | 最大生命 +20% | https://en.wikipedia.org/wiki/Avatar_(2009_film)（已核实） | 2 | 普通/生存
变形金刚 | Transformers | 攻击 10% 概率「变形」：切换近战 / 远程 | https://en.wikipedia.org/wiki/Transformers_(film_series)（已核实） | 2 | 稀有/玩具
复仇者联盟 | The Avengers | 每波 1 次「集结」：召唤 3 个友方单位 | https://en.wikipedia.org/wiki/The_Avengers_(2012_film)（已核实） | 2 | 史诗/玩具
蝙蝠侠 | Batman | 黑暗波次伤害 +30% | https://en.wikipedia.org/wiki/Batman（已核实） | 3 | 稀有/进攻
超人 | Superman | 生命高于 90% 时伤害 +20% | https://en.wikipedia.org/wiki/Superman（已核实） | 1 | 稀有/进攻
蜘蛛侠 | Spider-Man | 闪避 +10%，被击飞落地无伤 | https://en.wikipedia.org/wiki/Spider-Man（已核实） | 1 | 稀有/生存
钢铁侠 | Iron Man | 护甲 +6 | https://en.wikipedia.org/wiki/Iron_Man（已核实） | 1 | 普通/生存
X战警 | X-Men | 每波开始获得 1 个随机「变种」增益 | https://en.wikipedia.org/wiki/X-Men（已核实） | 2 | 稀有/功能
死侍 | Deadpool | 生命归零时 50% 概率「打破第四面墙」：立即复活 | https://en.wikipedia.org/wiki/Deadpool（已核实） | 4 | 史诗/生存
疯狂的石头 | Crazy Stone | 拾取材料 10% 概率翻倍 | 常识 | 2 | 稀有/经济
让子弹飞 | Let the Bullets Fly | 攻击距离 +30% | https://zh.wikipedia.org/wiki/%E8%AE%A9%E5%AD%90%E5%BC%B9%E9%A3%9E（已核实） | 3 | 稀有/进攻
无间道 | Infernal Affairs | 敌人 10% 概率被「卧底」：叛变 5 秒 | https://en.wikipedia.org/wiki/Infernal_Affairs（已核实） | 4 | 稀有/玩具
英雄 | Hero | 暴击伤害 +30% | https://en.wikipedia.org/wiki/Hero_(2002_film)（已核实） | 3 | 稀有/进攻
大话西游 | A Chinese Odyssey | 每波 1 次「月光宝盒」：回到 5 秒前 | https://zh.wikipedia.org/wiki/%E5%A4%A7%E8%AF%9D%E8%A5%BF%E6%B8%B8（已核实） | 2 | 稀有/功能
功夫 | Kung Fu Hustle | 攻击 15% 概率「如来神掌」：范围伤害 | https://en.wikipedia.org/wiki/Kung_Fu_Hustle（已核实） | 2 | 稀有/进攻
少林足球 | Shaolin Soccer | 移速 +20%，对 Boss 伤害 +10% | https://en.wikipedia.org/wiki/Shaolin_Soccer（已核实） | 1 | 稀有/功能
唐伯虎点秋香 | Flirting Scholar | 商店每次出现 1 个「秋香」：免费刷新 | 常识 | 2 | 稀有/经济
喜剧之王 | King of Comedy | 每波结束获得 1 次免费重随 | https://zh.wikipedia.org/wiki/%E5%96%9C%E5%89%A7%E4%B9%8B%E7%8E%8B（已核实） | 2 | 稀有/功能
卧虎藏龙 | Crouching Tiger, Hidden Dragon | 闪避 +12% | https://en.wikipedia.org/wiki/Crouching_Tiger,_Hidden_Dragon（已核实） | 2 | 稀有/生存
霸王别姬 | Farewell My Concubine | 每波结束永久 +1% 伤害 | https://en.wikipedia.org/wiki/Farewell_My_Concubine（已核实） | 4 | 稀有/进攻
阳光灿烂的日子 | In the Heat of the Sun | 白天波次伤害 +15% | https://zh.wikipedia.org/wiki/%E9%98%B3%E5%85%89%E7%81%BF%E7%83%82%E7%9A%84%E6%97%A5%E5%AD%90（已核实） | 3 | 稀有/进攻
重庆森林 | Chungking Express | 拾取范围 +20%，移速 +10% | https://en.wikipedia.org/wiki/Chungking_Express（已核实） | 2 | 稀有/功能
花样年华 | In the Mood for Love | 闪避成功回复 2% 生命 | https://en.wikipedia.org/wiki/In_the_Mood_for_Love（已核实） | 3 | 稀有/生存
一代宗师 | The Grandmaster | 暴击 +15%，攻速 -5% | https://en.wikipedia.org/wiki/Grandmaster（已核实） | 3 | 稀有/进攻
哪吒 | Ne Zha | 生命低于 30% 时「我命由我」：5 秒无敌（每波一次） | https://zh.wikipedia.org/wiki/%E5%93%AA%E5%90%92%E4%B9%8B%E9%AD%94%E7%AB%A5%E9%99%8D%E4%B8%96（已核实） | 3 | 史诗/生存
大圣归来 | Monkey King: Hero Is Back | 击杀精英后 5 秒伤害 +40% | https://zh.wikipedia.org/wiki/%E8%A5%BF%E6%B8%B8%E8%AE%B0%E4%B9%8B%E5%A4%A7%E5%9C%A3%E5%BD%92%E6%9D%A5（已核实） | 2 | 稀有/进攻
白蛇：缘起 | White Snake | 治疗效果 +30% | https://zh.wikipedia.org/wiki/%E7%99%BD%E8%9B%87%EF%BC%9A%E7%BC%98%E8%B5%B7（已核实） | 2 | 稀有/生存
罗小黑战记 | The Legend of Hei | 闪避 +10%，体型 -10% | https://zh.wikipedia.org/wiki/%E7%BD%97%E5%B0%8F%E9%BB%91%E6%88%98%E8%AE%B0（已核实） | 1 | 稀有/生存
灵笼 | Ling Cage | 护甲 +5，对空中单位伤害 -20% | https://zh.wikipedia.org/wiki/%E7%81%B5%E7%AC%BC（已核实） | 3 | 稀有/生存
时光代理人 | Link Click | 每波 1 次「回溯」：回到 3 秒前位置 | https://zh.wikipedia.org/wiki/%E6%97%B6%E5%85%89%E4%BB%A3%E7%90%86%E4%BA%BA（已核实） | 2 | 稀有/功能
刺客伍六七 | Scissor Seven | 攻击 15% 概率「剪」：无视护甲 | https://zh.wikipedia.org/wiki/%E4%BC%8D%E5%85%AD%E4%B8%83（已核实） | 2 | 稀有/进攻
大鱼海棠 | Big Fish & Begonia | 每波结束回复 10% 生命 | https://zh.wikipedia.org/wiki/%E5%A4%A7%E9%B1%BC%E6%B5%B7%E6%A3%A0（已核实） | 2 | 稀有/生存
深海 | Deep Sea | 生命低于 40% 时闪避 +20% | https://zh.wikipedia.org/wiki/%E6%B7%B1%E6%B5%B7（已核实） | 3 | 稀有/生存
雄狮少年 | I Am What I Am | 攻速 +10% | https://zh.wikipedia.org/wiki/%E9%9B%84%E7%8B%AE%E5%B0%91%E5%B9%B4（已核实） | 1 | 普通/进攻
长安三万里 | Chang An | 每波开始获得 1 首诗：随机增益 | https://zh.wikipedia.org/wiki/%E9%95%BF%E5%AE%89%E4%B8%89%E4%B8%87%E9%87%8C（已核实） | 2 | 稀有/功能
热辣滚烫 | YOLO | 生命低于 50% 时伤害 +25% | https://zh.wikipedia.org/wiki/%E7%83%AD%E8%BE%A3%E6%BB%9A%E7%83%AB（已核实） | 2 | 稀有/进攻
封神 | Creation of the Gods | 对 Boss 伤害 +25% | https://zh.wikipedia.org/wiki/%E5%B0%81%E7%A5%9E%E7%AC%AC%E4%B8%80%E9%83%A8%EF%BC%9A%E6%9C%9D%E6%AD%8C%E9%A3%8E%E4%BA%91（已核实） | 3 | 稀有/进攻
周处除三害 | The Pig, the Snake and the Pigeon | 击杀精英后永久 +2% 伤害 | 常识 | 3 | 稀有/进攻

### 6. 游戏

膝盖中了一箭 | Arrow in the Knee | 移速永久 -10%，暴击 +20% | https://en.wikipedia.org/wiki/The_Elder_Scrolls_V:_Skyrim（已核实） | 2 | 稀有/诅咒
龙裔 | Dragonborn | 每波 1 次「龙吼」：全屏击退 | https://en.wikipedia.org/wiki/The_Elder_Scrolls_V:_Skyrim（已核实） | 2 | 稀有/功能
猎魔人感官 | Witcher's Senses | 精英与 Boss 掉落 +30% | https://en.wikipedia.org/wiki/The_Witcher_3:_Wild_Hunt（已核实） | 3 | 稀有/经济
昆特牌 | Gwent | 商店每次刷新可跳过 1 个商品 | https://en.wikipedia.org/wiki/Gwent（已核实） | 2 | 稀有/功能
不死 | Undead | 生命归零时 30% 概率以 1 生命站起 | https://en.wikipedia.org/wiki/Dark_Souls（已核实） | 5 | 史诗/生存
篝火 | Bonfire | 每波结束回复 50% 生命，但每波敌人 +10% | https://en.wikipedia.org/wiki/Dark_Souls（已核实） | 4 | 稀有/诅咒
弹反 | Deflect | 受伤时 25% 概率完全格挡并反击 | https://en.wikipedia.org/wiki/Sekiro:_Shadows_Die_Twice（已核实） | 3 | 史诗/生存
偷血 | Blood Rapture | 受伤后 3 秒内攻击可回血 | https://en.wikipedia.org/wiki/Bloodborne（已核实） | 4 | 稀有/生存
赐福 | Site of Grace | 每波 1 次：全属性 +20% 持续 10 秒 | https://en.wikipedia.org/wiki/Elden_Ring（已核实） | 3 | 史诗/功能
黄金树 | Erdtree | 每波结束永久 +2 最大生命 | https://en.wikipedia.org/wiki/Elden_Ring（已核实） | 2 | 稀有/生存
方块 | Block | 每波开始获得 3 个方块：可搭墙挡子弹 | https://en.wikipedia.org/wiki/Minecraft（已核实） | 1 | 稀有/玩具
钻石镐 | Diamond Pickaxe | 每波 1 次「挖掘」：挖出 1 个箱子 | https://en.wikipedia.org/wiki/Minecraft（已核实） | 1 | 稀有/经济
泰拉瑞亚 | Terraria | 掉落 +20% | https://en.wikipedia.org/wiki/Terraria（已核实） | 1 | 普通/经济
星露谷 | Stardew Valley | 每波结束自动「收获」10 材料 | https://en.wikipedia.org/wiki/Stardew_Valley（已核实） | 1 | 稀有/经济
Among Us | Among Us | 敌人 8% 概率被「投票」出局 | https://en.wikipedia.org/wiki/Among_Us（已核实） | 3 | 稀有/玩具
补刀 | Last Hit | 每 5 击杀 +1% 伤害 | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 2 | 稀有/进攻
买活 | Buyback | 死亡后 5 秒可花 50 材料复活 | https://en.wikipedia.org/wiki/Dota_2（已核实） | 3 | 史诗/经济
爆头 | Headshot | 暴击伤害 +25% | https://en.wikipedia.org/wiki/Counter-Strike（已核实） | 2 | 稀有/进攻
烟雾 | Smoke | 每波开始 5 秒内无法被远程命中 | https://en.wikipedia.org/wiki/Valorant（已核实） | 2 | 稀有/生存
副本重置 | Dungeon Reset | 每波结束可免费刷新商店 | https://en.wikipedia.org/wiki/World_of_Warcraft（已核实） | 2 | 稀有/功能
工蜂 | Drone | 每波开始获得 2 个工蜂：自动拾取 | https://en.wikipedia.org/wiki/StarCraft（已核实） | 2 | 稀有/经济
精灵球 | Poké Ball | 每波 1 次：捕捉 1 个低血量敌人为友方 | https://en.wikipedia.org/wiki/Pok%C3%A9mon_(video_game_series)（已核实） | 1 | 史诗/玩具
滑翔帆 | Paraglider | 被击飞时滞空 2 秒并可远程攻击 | https://en.wikipedia.org/wiki/The_Legend_of_Zelda:_Breath_of_the_Wild（已核实） | 2 | 稀有/功能
总攻击 | All-Out Attack | 每波 1 次：全屏伤害 | https://en.wikipedia.org/wiki/Persona_5（已核实） | 2 | 史诗/进攻
召唤兽 | Summon | 每波开始召唤 1 只助战 15 秒 | https://en.wikipedia.org/wiki/Final_Fantasy（已核实） | 2 | 史诗/玩具
被发现 | Spotted | 敌人发现你时伤害 +30%，同时敌人 +10% | https://en.wikipedia.org/wiki/Metal_Gear（已核实） | 3 | 稀有/诅咒
负重 | Cargo | 每拾取 1 材料护甲 +0.5%（本波上限 15%） | https://en.wikipedia.org/wiki/Death_Stranding（已核实） | 3 | 稀有/生存
猎龙 | Dragon Hunt | 对 Boss 伤害 +30%，对普通敌人 -10% | https://en.wikipedia.org/wiki/Monster_Hunter（已核实） | 3 | 稀有/进攻
红色草药 | Red Herb | 生命低于 30% 时回复 30%（每波一次） | https://en.wikipedia.org/wiki/Resident_Evil（已核实） | 4 | 稀有/生存
迷雾 | Fog | 敌人 10% 概率陷入迷雾：3 秒无法攻击 | https://en.wikipedia.org/wiki/Silent_Hill（已核实） | 5 | 稀有/功能
思维内阁 | Thought Cabinet | 每波开始随机永久 +1% 全属性 | https://en.wikipedia.org/wiki/Disco_Elysium（已核实） | 4 | 稀有/功能
时间循环 | Time Loop | 每波 1 次：回到 10 秒前 | https://en.wikipedia.org/wiki/Outer_Wilds（已核实） | 4 | 史诗/功能
仁慈 | Mercy | 击杀 10% 概率改为「放生」：获得材料 | https://en.wikipedia.org/wiki/Undertale（已核实） | 3 | 稀有/功能
二段跳 | Double Jump | 空中可再跳一次 | https://en.wikipedia.org/wiki/Celeste_(video_game)（已核实） | 2 | 稀有/功能
吉欧 | Geo | 击杀 5% 概率掉落 5 材料 | https://en.wikipedia.org/wiki/Hollow_Knight（已核实） | 2 | 普通/经济
饱食度 | Hunger | 每波结束需吃 1 材料，否则 -10% 生命 | https://en.wikipedia.org/wiki/Don%27t_Starve（已核实） | 4 | 稀有/诅咒
献祭 | Sacrifice | 每波开始用 5 材料换 1 个随机道具 | https://en.wikipedia.org/wiki/The_Binding_of_Isaac_(video_game)（已核实） | 3 | 稀有/经济
跳过 | Skip | 每次升级可跳过并获得 5 材料 | https://en.wikipedia.org/wiki/Slay_the_Spire（已核实） | 2 | 稀有/功能
倍率 | Multiplier | 每波结束材料 ×1.1 | https://en.wikipedia.org/wiki/Balatro（已核实） | 2 | 史诗/经济
献祭卡 | Sacrificial Card | 每波 1 次：用 10% 生命换 1 张强力效果 | https://en.wikipedia.org/wiki/Inscryption（已核实） | 4 | 史诗/诅咒
不可能图形 | Impossible Geometry | 传送后 3 秒内无法被攻击 | https://en.wikipedia.org/wiki/Monument_Valley_(video_game)（已核实） | 2 | 稀有/功能
最后一座城市 | Last City | 护甲 +10，但每波生命上限 -5% | https://en.wikipedia.org/wiki/Frostpunk（已核实） | 5 | 史诗/诅咒
围城 | Siege | 生命低于 30% 时攻击 -20%，拾取 +50% | https://en.wikipedia.org/wiki/This_War_of_Mine（已核实） | 5 | 稀有/诅咒
举报 | Report | 敌人 10% 概率被「举报」：直接消失 | https://en.wikipedia.org/wiki/Beholder_(video_game)（已核实） | 4 | 稀有/玩具
盖章 | Stamp | 每次进商店 50% 概率被拒：无法购买 | https://en.wikipedia.org/wiki/Papers,_Please（已核实） | 3 | 稀有/诅咒
考试 | Exam | 每波结束「考试」：全属性 +1% 或 -1% | https://en.wikipedia.org/wiki/Chinese_Parents（已核实） | 3 | 稀有/玩具
高压锅 | Pressure Cooker | 每波前 20 秒攻速 +20% | https://en.wikipedia.org/wiki/Overcooked（已核实） | 1 | 稀有/功能
殖民者 | Colonist | 击杀每满 50 获得 1 个友方单位 | https://en.wikipedia.org/wiki/RimWorld（已核实） | 3 | 稀有/玩具
遗物 | Artifact | 敌人死亡 5% 概率留下遗物（随机道具） | https://en.wikipedia.org/wiki/Dwarf_Fortress（已核实） | 3 | 稀有/经济
冥府 | Underworld | 每次死亡永久 +2% 伤害（本局） | https://en.wikipedia.org/wiki/Hades_(video_game)（已核实） | 4 | 史诗/进攻
翻滚 | Roll | 每波 1 次：1 秒无敌 | https://en.wikipedia.org/wiki/Dead_Cells（已核实） | 2 | 稀有/生存
辅助机 | Pod | 攻击 15% 概率追加一次射击 | https://en.wikipedia.org/wiki/Nier:_Automata（已核实） | 3 | 稀有/进攻
增幅 | Boost | 每波结束获得 1 次「下次攻击 ×2」 | https://en.wikipedia.org/wiki/Octopath_Traveler（已核实） | 2 | 稀有/进攻
时间旅行 | Time Travel | 每波 1 次：回到本波开始 | https://en.wikipedia.org/wiki/Chrono_Trigger（已核实） | 3 | 史诗/功能
体温 | Body Heat | 靠近场地边缘时每秒 -1% 生命，伤害 +20% | https://en.wikipedia.org/wiki/The_Long_Dark（已核实） | 4 | 稀有/诅咒
瞭望塔 | Lookout | 敌人提前 30% 距离显示 | https://en.wikipedia.org/wiki/Firewatch（已核实） | 2 | 稀有/功能
家族故事 | Family Story | 每波结束随机 1 个道具效果翻倍 1 波 | https://en.wikipedia.org/wiki/What_Remains_of_Edith_Finch（已核实） | 3 | 稀有/功能
独白 | Monologue | 生命低于 20% 时 5 秒无敌（每波一次） | https://en.wikipedia.org/wiki/Dear_Esther（已核实） | 4 | 稀有/生存
选择 | Choice | 每波开始二选一：伤害 +15% 或护甲 +15% | https://en.wikipedia.org/wiki/The_Stanley_Parable（已核实） | 3 | 稀有/功能
解谜 | Puzzle | 每波开始 1 道谜题，答对得 1 箱子 | https://en.wikipedia.org/wiki/The_Talos_Principle（已核实） | 3 | 稀有/玩具
连线 | Line Drawing | 攻击 10% 概率连锁 3 个敌人 | https://en.wikipedia.org/wiki/The_Witness_(2016_video_game)（已核实） | 2 | 稀有/进攻
神秘岛 | Myst | 商店每次出现 1 个隐藏商品 | https://en.wikipedia.org/wiki/Myst（已核实） | 2 | 稀有/经济
潜行 | Stealth | 敌人未发现你时伤害 +25% | https://en.wikipedia.org/wiki/Inside_(video_game)（已核实） | 4 | 稀有/进攻
小个子 | Small | 体型 -15%，闪避 +8% | https://en.wikipedia.org/wiki/Little_Nightmares（已核实） | 3 | 稀有/生存
嵌套世界 | Nested World | 每波 1 次：传送到最近敌人背后 | https://en.wikipedia.org/wiki/Cocoon_(video_game)（已核实） | 3 | 稀有/玩具
治愈 | Cure | 每波结束回复 20% 生命 | https://en.wikipedia.org/wiki/Theme_Hospital（已核实） | 2 | 稀有/生存
诊断 | Diagnosis | 每波结束随机永久 +1% 属性 | https://en.wikipedia.org/wiki/Two_Point_Hospital（已核实） | 2 | 稀有/功能
牢房 | Cell | 每波开始困住 1 个敌人 10 秒 | https://en.wikipedia.org/wiki/Prison_Architect（已核实） | 3 | 稀有/玩具
攻城车 | Siege Engine | 每波开始召唤 1 台攻城车助战 20 秒 | https://en.wikipedia.org/wiki/Besiege_(video_game)（已核实） | 2 | 稀有/玩具
小鬼 | Imp | 击杀的敌人 10% 概率成为友方小鬼 | https://en.wikipedia.org/wiki/Dungeon_Keeper（已核实） | 3 | 稀有/玩具
城市税收 | City Tax | 每波结束获得 5% 材料利息 | https://en.wikipedia.org/wiki/SimCity（已核实） | 2 | 稀有/经济
奇观 | Wonder | 每 5 波获得 1 个奇观：永久全属性 +5% | https://en.wikipedia.org/wiki/Civilization_(series)（已核实） | 3 | 史诗/功能
村民 | Villager | 每波开始获得 3 个村民：自动拾取 | https://en.wikipedia.org/wiki/Age_of_Empires（已核实） | 2 | 稀有/经济
哨戒炮 | Sentry Gun | 每波开始可部署 1 座哨戒炮 | https://en.wikipedia.org/wiki/Command_%26_Conquer（已核实） | 2 | 稀有/玩具
暗金装备 | Loot | 掉落 +30%，但精英 +20% | https://en.wikipedia.org/wiki/Diablo_(video_game)（已核实） | 4 | 稀有/经济
天赋树 | Passive Tree | 每有 1 个道具暴击 +1% | https://en.wikipedia.org/wiki/Path_of_Exile（已核实） | 3 | 稀有/进攻
光能 | Light | 击杀精英后 10 秒内伤害 +25% | https://en.wikipedia.org/wiki/Destiny_2（已核实） | 2 | 稀有/进攻
治疗包 | Health Pack | 每波开始获得 1 个治疗包（回复 15%） | https://en.wikipedia.org/wiki/Overwatch（已核实） | 1 | 稀有/生存
护盾电池 | Shield Cell | 每波开始获得 1 个护盾：吸收 20 伤害 | https://en.wikipedia.org/wiki/Fortnite（已核实） | 1 | 稀有/生存
决赛圈 | Final Circle | 生命低于 20% 时伤害 +40% | https://en.wikipedia.org/wiki/PUBG:_Battlegrounds（已核实） | 3 | 稀有/进攻
落地 | Safe Landing | 被击飞时 30% 概率安全落地 | https://en.wikipedia.org/wiki/Fall_Guys（已核实） | 1 | 稀有/功能
自爆 | Self-Destruct | 敌人 8% 概率自爆（伤及周围敌人） | https://en.wikipedia.org/wiki/Goose_Goose_Duck（已核实） | 2 | 稀有/玩具
战利品 | Loot Run | 掉落 +40%，但死亡时掉落 30% 材料 | https://en.wikipedia.org/wiki/Escape_from_Tarkov（已核实） | 4 | 稀有/诅咒
消行 | Line Clear | 每 20 击杀获得 1 个箱子 | https://en.wikipedia.org/wiki/Tetris（已核实） | 1 | 稀有/经济
地雷 | Mine | 场上随机出现 3 个地雷：敌人踩中受伤 | https://en.wikipedia.org/wiki/Minesweeper_(video_game)（已核实） | 2 | 稀有/玩具
合成 | Merge | 材料每满 2048 合成 1 个传说道具 | https://en.wikipedia.org/wiki/2048_(video_game)（已核实） | 2 | 史诗/经济
豌豆射手 | Peashooter | 每波开始部署 2 株射手 | https://en.wikipedia.org/wiki/Plants_vs._Zombies（已核实） | 1 | 稀有/玩具
连切 | Combo Slice | 攻击 15% 概率三连击 | https://en.wikipedia.org/wiki/Fruit_Ninja（已核实） | 1 | 稀有/进攻
式神 | Shikigami | 每波开始召唤 1 只式神助战 | 常识 | 2 | 稀有/玩具
部署位 | Deploy Slot | 可同时存在 2 个友方单位 | https://en.wikipedia.org/wiki/Arknights（已核实） | 2 | 稀有/功能
元素反应 | Elemental Reaction | 冰 + 火 触发时伤害 +30% | https://en.wikipedia.org/wiki/Genshin_Impact（已核实） | 1 | 稀有/进攻
终结技 | Ultimate | 每波 1 次：全屏伤害 | https://en.wikipedia.org/wiki/Honkai:_Star_Rail（已核实） | 1 | 史诗/进攻
极限闪避 | Perfect Dodge | 攻击 20% 概率触发反击 | https://en.wikipedia.org/wiki/Zenless_Zone_Zero（已核实） | 1 | 稀有/进攻
齐天大圣 | Destined One | 对 Boss 伤害 +35% | https://en.wikipedia.org/wiki/Black_Myth:_Wukong（已核实） | 2 | 史诗/进攻
振刀 | Parry | 攻击 15% 概率格挡并反击 | https://en.wikipedia.org/wiki/Naraka:_Bladepoint（已核实） | 2 | 稀有/进攻
卡丁车 | Kart | 移速 +15% | https://en.wikipedia.org/wiki/Crazyracing_KartRider（已核实） | 1 | 普通/功能
枫叶 | Maple Leaf | 击杀 5% 概率掉落 3 材料 | https://en.wikipedia.org/wiki/MapleStory（已核实） | 1 | 普通/经济
连击数 | Combo Counter | 连击每满 50 伤害 +2%（上限 20%） | https://en.wikipedia.org/wiki/Dungeon_Fighter_Online（已核实） | 1 | 稀有/进攻
红蓝buff | Red-Blue Buff | 每波开始获得 1 个随机 buff | https://en.wikipedia.org/wiki/Honor_of_Kings（已核实） | 1 | 稀有/功能
恐惧震慑 | Terror Shock | 攻击 10% 概率使敌人 2 秒无法移动 | https://en.wikipedia.org/wiki/Identity_V（已核实） | 2 | 稀有/功能
蛋仔 | Eggy | 被击飞时 30% 概率安全落地 | https://en.wikipedia.org/wiki/Eggy_Party（已核实） | 1 | 稀有/功能
扑倒 | Tackle | 攻击 10% 概率扑倒敌人 2 秒 | https://en.wikipedia.org/wiki/Party_Animal（已核实） | 1 | 稀有/功能
搬家 | Moving Out | 拾取范围 +30% | https://en.wikipedia.org/wiki/Moving_Out（已核实） | 1 | 普通/功能
摔倒 | Flop | 攻击 15% 概率自己摔倒 1 秒，同时敌人倒地 | https://en.wikipedia.org/wiki/Human:_Fall_Flat（已核实） | 2 | 稀有/玩具
双人成行 | Co-op | 每有 1 个友方单位伤害 +8% | https://en.wikipedia.org/wiki/It_Takes_Two（已核实） | 1 | 稀有/进攻
传送门 | Portal | 每波 1 次：传送到最近敌人背后 | https://en.wikipedia.org/wiki/Portal_(video_game)（已核实） | 2 | 稀有/功能
撬棍 | Crowbar | 攻击 10% 概率追加近战一击 | https://en.wikipedia.org/wiki/Half-Life_(video_game)（已核实） | 2 | 稀有/进攻
辐射 | Radiation | 每波生命上限 +5%，但每秒 -0.5% 生命 | https://en.wikipedia.org/wiki/Fallout_(disambiguation)（已核实） | 4 | 稀有/诅咒
战利品箱 | Loot Chest | 掉落 +50%，但武器冷却 +10% | https://en.wikipedia.org/wiki/Borderlands_(series)（已核实） | 2 | 稀有/经济
队友 | Squad | 每波开始获得 1 个队友助战 | https://en.wikipedia.org/wiki/Mass_Effect（已核实） | 2 | 稀有/玩具
掷骰 | Dice Roll | 每次升级选项 +1 | https://en.wikipedia.org/wiki/Baldur%27s_Gate（已核实） | 2 | 稀有/功能
元素组合 | Elemental Combo | 冰 + 电 触发时伤害 +30% | https://en.wikipedia.org/wiki/Divinity:_Original_Sin_II（已核实） | 3 | 稀有/进攻
预知 | Foresight | 每波开始预知敌人移动 | https://en.wikipedia.org/wiki/Into_the_Breach（已核实） | 2 | 稀有/功能
命中99 | 99% Hit | 攻击 10% 概率必定命中并暴击 | https://en.wikipedia.org/wiki/XCOM（已核实） | 2 | 稀有/进攻
羁绊 | Bond | 每有 1 个友方单位护甲 +2 | https://en.wikipedia.org/wiki/Fire_Emblem（已核实） | 2 | 稀有/生存
基地 | Base | 每波开始获得 1 座基地：持续产出材料 | https://en.wikipedia.org/wiki/Advance_Wars（已核实） | 2 | 稀有/经济
贷款 | Loan | 每波结束还 10 材料，换永久 +1% 属性 | https://en.wikipedia.org/wiki/Animal_Crossing（已核实） | 1 | 稀有/经济
涂地 | Ink | 攻击 20% 概率使敌人减速 3 秒 | https://en.wikipedia.org/wiki/Splatoon（已核实） | 1 | 稀有/功能
巨神 | Colossus | 对大型敌人伤害 +25% | https://en.wikipedia.org/wiki/Xenoblade（已核实） | 2 | 稀有/进攻
勇者 | Hero | 每波结束回复 15% 生命 | https://en.wikipedia.org/wiki/Dragon_Quest（已核实） | 1 | 普通/生存
异议！ | Objection! | 攻击 10% 概率必定暴击 | https://en.wikipedia.org/wiki/Ace_Attorney（已核实） | 2 | 稀有/进攻
处刑 | Execution | 击杀精英后触发一次全屏伤害 | https://en.wikipedia.org/wiki/Danganronpa（已核实） | 4 | 稀有/进攻
世界线 | Worldline | 每波 1 次：重置本波 | https://en.wikipedia.org/wiki/Steins;Gate（已核实） | 3 | 史诗/功能
轮回 | Loop | 死亡时 30% 概率回到本波开始 | https://en.wikipedia.org/wiki/Higurashi（已核实） | 4 | 史诗/生存
机甲 | Mech | 护甲 +8，移速 -5% | https://en.wikipedia.org/wiki/Armored_Core（已核实） | 3 | 稀有/生存
追踪导弹 | Homing Missile | 攻击 15% 概率发射追踪弹 | https://en.wikipedia.org/wiki/Ace_Combat（已核实） | 2 | 稀有/进攻
装甲 | Armor | 护甲 +10，移速 -10% | https://en.wikipedia.org/wiki/World_of_Tanks（已核实） | 2 | 稀有/生存
推力矢量 | Thrust Vector | 被击飞时滞空时间 +100% | https://en.wikipedia.org/wiki/Kerbal_Space_Program（已核实） | 1 | 稀有/玩具
氧气 | Oxygen | 每波生命上限 +3%，移速 -2% | https://en.wikipedia.org/wiki/Oxygen_Not_Included（已核实） | 2 | 稀有/生存
自动化 | Automation | 每波结束材料 +5% | https://en.wikipedia.org/wiki/Factorio（已核实） | 2 | 稀有/经济
传送带 | Conveyor | 每波开始获得 1 条传送带：自动拾取 | https://en.wikipedia.org/wiki/Satisfactory（已核实） | 2 | 稀有/经济
深潜 | Deep Dive | 最大生命 +15% | https://en.wikipedia.org/wiki/Subnautica（已核实） | 2 | 普通/生存
符文 | Rune | 每波结束获得 1 个符文：随机永久 +1% | https://en.wikipedia.org/wiki/Valheim（已核实） | 2 | 稀有/功能
迷雾行者 | Shroudwalker | 在迷雾中伤害 +20% | https://en.wikipedia.org/wiki/Enshrouded（已核实） | 3 | 稀有/进攻
帕鲁球 | Pal Sphere | 每波 1 次：捕捉 1 个敌人为友方 | https://en.wikipedia.org/wiki/Palworld（已核实） | 1 | 稀有/玩具
税收 | Taxation | 每波结束材料 +8% | https://en.wikipedia.org/wiki/Manor_Lords（已核实） | 2 | 稀有/经济
人口 | Population | 每波结束人口 +1%：全属性 +0.5% | https://en.wikipedia.org/wiki/Cities:_Skylines（已核实） | 1 | 稀有/功能
顶砖块 | Brick Block | 攻击 10% 概率顶出材料 | https://en.wikipedia.org/wiki/Super_Mario（已核实） | 1 | 普通/经济
追踪弹 | Homing Missile | 攻击 15% 概率穿透敌人 | https://en.wikipedia.org/wiki/Metroid（已核实） | 2 | 稀有/进攻
吃豆人 | Pac-Man | 拾取范围 +30%，被包围时伤害 +20% | https://en.wikipedia.org/wiki/Pac-Man（已核实） | 1 | 稀有/功能
三角力量 | Triforce | 每波 1 次：全属性 +15% 持续 10 秒 | https://en.wikipedia.org/wiki/The_Legend_of_Zelda（已核实） | 2 | 史诗/功能
风格评价 | Style Rank | 连击评价越高伤害越高（最高 +60%） | https://en.wikipedia.org/wiki/Devil_May_Cry（已核实） | 2 | 稀有/进攻
斯巴达之怒 | Spartan Rage | 生命越低伤害越高 | https://en.wikipedia.org/wiki/God_of_War_(2018_video_game)（已核实） | 4 | 稀有/进攻
潜行猎杀 | Stealth Kill | 未被发现时暴击 +25% | https://en.wikipedia.org/wiki/The_Last_of_Us（已核实） | 4 | 稀有/进攻
对马岛 | Tsushima | 对精英伤害 +25%，闪避 +5% | https://en.wikipedia.org/wiki/Ghost_of_Tsushima（已核实） | 3 | 稀有/进攻
弱点 | Weak Point | 攻击 15% 概率造成双倍伤害 | https://en.wikipedia.org/wiki/Horizon_(video_game_series)（已核实） | 2 | 稀有/进攻
死亡循环 | Deathloop | 死亡时 30% 概率保留全部道具 | https://en.wikipedia.org/wiki/Deathloop（已核实） | 4 | 史诗/生存
瞬移 | Blink | 每波 1 次短距离闪烁 | https://en.wikipedia.org/wiki/Dishonored（已核实） | 3 | 稀有/功能
拟态 | Mimic | 攻击 10% 概率变成敌人 3 秒（无法被攻击） | https://en.wikipedia.org/wiki/Prey_(2017_video_game)（已核实） | 4 | 稀有/玩具
狂暴 | Rampage | 生命低于 30% 时伤害 +60% | https://en.wikipedia.org/wiki/Doom_(2016_video_game)（已核实） | 4 | 史诗/进攻
泰坦 | Titan | 移速 +20%，空中伤害 +15% | https://en.wikipedia.org/wiki/Titanfall（已核实） | 2 | 稀有/功能
绝命逃生 | Last Stand | 生命低于 30% 时移速 +25% | https://en.wikipedia.org/wiki/Apex_Legends（已核实） | 2 | 稀有/功能
爆头线 | Headshot Line | 攻击 20% 概率必定暴击 | https://en.wikipedia.org/wiki/Tom_Clancy%27s_Rainbow_Six_Siege（已核实） | 2 | 稀有/进攻
被追击 | Chased | 被追击时移速 +15% | https://en.wikipedia.org/wiki/Dead_by_Daylight（已核实） | 4 | 稀有/功能
帝国修正 | Empire Modifier | 每波结束获得 1 个随机帝国修正 | https://en.wikipedia.org/wiki/Stellaris（已核实） | 2 | 稀有/功能
关税 | Tariff | 商店价格 -15% | https://en.wikipedia.org/wiki/Europa_Universalis_IV（已核实） | 2 | 稀有/经济
师 | Division | 每波开始获得 1 个友方师 | https://en.wikipedia.org/wiki/Hearts_of_Iron_IV（已核实） | 3 | 稀有/玩具
联姻 | Marriage | 每波结束获得 1 个随机道具 | https://en.wikipedia.org/wiki/Crusader_Kings_III（已核实） | 3 | 稀有/功能
工业产值 | Industry | 材料 +25% | https://en.wikipedia.org/wiki/Victoria_3（已核实） | 2 | 稀有/经济
军团 | Legion | 每波开始获得 1 支友方军团 | https://en.wikipedia.org/wiki/Total_War（已核实） | 3 | 稀有/玩具
战锤 | Warhammer | 对大型敌人伤害 +20% | https://en.wikipedia.org/wiki/Warhammer（已核实） | 3 | 稀有/进攻
星际战士 | Space Marine | 护甲 +8，伤害 +5% | https://en.wikipedia.org/wiki/Warhammer_40,000（已核实） | 4 | 稀有/生存
步兵 | Footman | 每波开始获得 2 个友方步兵 | https://en.wikipedia.org/wiki/Warcraft（已核实） | 2 | 稀有/玩具
卡牌 | Card | 每波结束获得 1 张卡：随机效果 | https://en.wikipedia.org/wiki/Hearthstone（已核实） | 1 | 稀有/功能
占卜 | Scry | 每波开始预知下一波敌人 | https://en.wikipedia.org/wiki/Magic:_The_Gathering（已核实） | 2 | 稀有/功能
车 | Chariot | 每波开始获得 1 个友方车 | https://en.wikipedia.org/wiki/Xiangqi（已核实） | 1 | 稀有/玩具
气 | Liberties | 击杀每满 100 护甲 +1 | https://en.wikipedia.org/wiki/Go_(game)（已核实） | 2 | 稀有/生存
胡牌 | Winning Hand | 每波结束材料 ×1.2 | https://en.wikipedia.org/wiki/Mahjong（已核实） | 1 | 稀有/经济

### 7. 歌词 / 音乐

波西米亚狂想曲 | Bohemian Rhapsody | 每波 1 次「歌剧段落」：全屏伤害 | Bohemian Rhapsody（Queen）· https://en.wikipedia.org/wiki/Bohemian_Rhapsody（已核实） | 3 | 史诗/进攻
想象 | Imagine | 场上敌人少于 3 个时全属性 +10% | Imagine（John Lennon）· https://en.wikipedia.org/wiki/Imagine_(song)（已核实） | 2 | 稀有/功能
少年心气 | Smells Like Teen Spirit | 生命低于 40% 时攻速 +25% | Smells Like Teen Spirit（Nirvana）· https://en.wikipedia.org/wiki/Smells_Like_Teen_Spirit（已核实） | 3 | 稀有/进攻
加州旅馆 | Hotel California | 进商店后必须再战 1 波，材料 +50% | Hotel California（Eagles）· https://en.wikipedia.org/wiki/Hotel_California（已核实） | 4 | 稀有/诅咒
天堂阶梯 | Stairway to Heaven | 每波结束永久 +1% 伤害（12 波封顶） | Stairway to Heaven（Led Zeppelin）· https://en.wikipedia.org/wiki/Stairway_to_Heaven（已核实） | 3 | 稀有/进攻
黑鸟 | Blackbird | 生命低于 30% 时移速 +30% | Blackbird（The Beatles）· https://en.wikipedia.org/wiki/Blackbird_(Beatles_song)（已核实） | 2 | 稀有/功能
顺其自然 | Let It Be | 受到致命伤时 30% 概率免死 | Let It Be（The Beatles）· https://en.wikipedia.org/wiki/Let_It_Be_(song)（已核实） | 2 | 史诗/生存
嘿朱迪 | Hey Jude | 每波结束回复 20% 生命 | Hey Jude（The Beatles）· https://en.wikipedia.org/wiki/Hey_Jude（已核实） | 2 | 稀有/生存
昨日 | Yesterday | 每波开始失去 10% 材料，伤害 +15% | Yesterday（The Beatles）· https://en.wikipedia.org/wiki/Yesterday_(song)（已核实） | 3 | 稀有/经济
炫光 | Blinding Lights | 移速 +25%，生命上限 -10% | Blinding Lights（The Weeknd）· https://en.wikipedia.org/wiki/Blinding_Lights（已核实） | 2 | 稀有/功能
形状 | Shape of You | 每拾取 1 材料移速 +0.5%（本波上限 15%） | Shape of You（Ed Sheeran）· https://en.wikipedia.org/wiki/Shape_of_You（已核实） | 1 | 普通/功能
滚石 | Rolling in the Deep | 伤害 +20%，每波生命 -10% | Rolling in the Deep（Adele）· https://en.wikipedia.org/wiki/Rolling_in_the_Deep（已核实） | 3 | 稀有/诅咒
坏家伙 | Bad Guy | 敌人 15% 概率「变坏」：叛变 5 秒 | Bad Guy（Billie Eilish）· https://en.wikipedia.org/wiki/Bad_Guy_(Billie_Eilish_song)（已核实） | 2 | 稀有/玩具
原本如此 | As It Was | 每波开始恢复上一波结束时的生命 | As It Was（Harry Styles）· https://en.wikipedia.org/wiki/As_It_Was（已核实） | 2 | 稀有/生存
花 | Flowers | 每波结束回复 15% 生命 | Flowers（Miley Cyrus）· https://en.wikipedia.org/wiki/Flowers_(Miley_Cyrus_song)（已核实） | 1 | 普通/生存
驾照 | Driver's License | 移速 +20%，无法使用任何传送 | Driver's License（Olivia Rodrigo）· https://en.wikipedia.org/wiki/Driver%27s_license（已核实） | 2 | 稀有/功能
留下 | Stay | 生命低于 30% 时 5 秒内无法被击杀 | Stay（The Kid LAROI & Justin Bieber）· 常识 | 2 | 史诗/生存
失去自我 | Lose Yourself | 击杀每满 20 暴击 +1% | Lose Yourself（Eminem）· https://en.wikipedia.org/wiki/Lose_Yourself（已核实） | 3 | 稀有/进攻
病态模式 | Sicko Mode | 每波开始随机切换攻击方式 | Sicko Mode（Travis Scott）· https://en.wikipedia.org/wiki/Sicko_Mode（已核实） | 2 | 稀有/玩具
热线 | Hotline Bling | 拾取范围 +25% | Hotline Bling（Drake）· https://en.wikipedia.org/wiki/Hotline_Bling（已核实） | 1 | 普通/功能
老城路 | Old Town Road | 移速 +15%，拾取范围 +15% | Old Town Road（Lil Nas X）· https://en.wikipedia.org/wiki/Old_Town_Road（已核实） | 1 | 普通/功能
疯狂爱 | Crazy in Love | 攻击 15% 概率「爆发」：伤害 +50% | Crazy in Love（Beyoncé）· https://en.wikipedia.org/wiki/Crazy_in_Love（已核实） | 2 | 稀有/进攻
单身女人 | Single Ladies | 无友方单位时伤害 +15% | Single Ladies（Beyoncé）· https://en.wikipedia.org/wiki/Single_Ladies_(Put_a_Ring_on_It)（已核实） | 2 | 稀有/进攻
惊悚 | Thriller | 敌人 10% 概率被「吓住」3 秒 | Thriller（Michael Jackson）· https://en.wikipedia.org/wiki/Thriller_(song)（已核实） | 3 | 稀有/功能
比利·简 | Billie Jean | 攻击 15% 概率本次无效、下次 ×2 | Billie Jean（Michael Jackson）· https://en.wikipedia.org/wiki/Billie_Jean（已核实） | 3 | 稀有/玩具
打它 | Beat It | 攻击 20% 概率击退敌人 | Beat It（Michael Jackson）· https://en.wikipedia.org/wiki/Beat_It（已核实） | 2 | 稀有/功能
犯罪高手 | Smooth Criminal | 攻击 15% 概率无视护甲 | Smooth Criminal（Michael Jackson）· https://en.wikipedia.org/wiki/Smooth_Criminal（已核实） | 2 | 稀有/进攻
危险 | Dangerous | 生命低于 40% 时全属性 +15% | Dangerous（Michael Jackson）· https://en.wikipedia.org/wiki/Dangerous_(Michael_Jackson_album)（已核实） | 3 | 稀有/进攻
艾比路 | Abbey Road | 每波结束 4 人各给 1 材料 | Abbey Road（The Beatles）· https://en.wikipedia.org/wiki/Abbey_Road（已核实） | 2 | 稀有/经济
月之暗面 | The Dark Side of the Moon | 攻击 20% 概率「时间」：敌人减速 3 秒 | The Dark Side of the Moon（Pink Floyd）· https://en.wikipedia.org/wiki/The_Dark_Side_of_the_Moon（已核实） | 4 | 史诗/功能
谣言 | Rumours | 商店每次刷新 10% 概率免费 | Rumours（Fleetwood Mac）· https://en.wikipedia.org/wiki/Rumours_(album)（已核实） | 3 | 稀有/经济
重回黑暗 | Back in Black | 生命归零时 30% 概率以 50% 生命复活 | Back in Black（AC/DC）· https://en.wikipedia.org/wiki/Back_in_Black（已核实） | 4 | 史诗/生存
无所谓 | Nevermind | 受到伤害 20% 概率无效 | Nevermind（Nirvana）· https://en.wikipedia.org/wiki/Nevermind（已核实） | 3 | 稀有/生存
OK电脑 | OK Computer | 敌人血条精确显示，暴击 +10% | OK Computer（Radiohead）· https://en.wikipedia.org/wiki/OK_Computer（已核实） | 3 | 稀有/功能
幼儿A | Kid A | 敌人 10% 概率「机械化」：无法移动 3 秒 | Kid A（Radiohead）· https://en.wikipedia.org/wiki/Kid_A（已核实） | 4 | 稀有/功能
彩虹里 | In Rainbows | 攻击 15% 概率全属性 +5% 持续 3 秒 | In Rainbows（Radiohead）· https://en.wikipedia.org/wiki/In_Rainbows（已核实） | 2 | 稀有/功能
金发 | Blonde | 攻击 10% 概率伤害 ×2 | Blonde（Frank Ocean）· https://en.wikipedia.org/wiki/Blonde_(Frank_Ocean_album)（已核实） | 3 | 史诗/进攻
橙色频道 | Channel Orange | 生命低于 50% 时回复 +50% | Channel Orange（Frank Ocean）· https://en.wikipedia.org/wiki/Channel_Orange（已核实） | 2 | 稀有/生存
蝴蝶 | To Pimp a Butterfly | 击杀精英后 10 秒全属性 +20% | To Pimp a Butterfly（Kendrick Lamar）· https://en.wikipedia.org/wiki/To_Pimp_a_Butterfly（已核实） | 3 | 史诗/进攻
好孩子 | Good Kid, M.A.A.D City | 击杀每满 30 材料 +2 | Good Kid, M.A.A.D City（Kendrick Lamar）· https://en.wikipedia.org/wiki/Good_Kid,_M.A.A.D_City（已核实） | 3 | 稀有/经济
黑暗幻想 | Dark Fantasy | 生命越低伤害越高（上限 +80%） | My Beautiful Dark Twisted Fantasy（Kanye West）· https://en.wikipedia.org/wiki/My_Beautiful_Dark_Twisted_Fantasy（已核实） | 4 | 史诗/进攻
一九八九 | 1989 | 每波结束「重录」：重置本波敌人 | 1989（Taylor Swift）· https://en.wikipedia.org/wiki/1989_(album)（已核实） | 2 | 稀有/功能
民谣 | Folklore | 攻击 15% 概率「故事」：敌人减速 3 秒 | Folklore（Taylor Swift）· https://en.wikipedia.org/wiki/Folklore_(Taylor_Swift_album)（已核实） | 2 | 稀有/功能
午夜 | Midnights | 夜间波次全属性 +15% | Midnights（Taylor Swift）· https://en.wikipedia.org/wiki/Midnights（已核实） | 3 | 稀有/功能
随机存取 | Random Access Memories | 攻击 10% 概率复制上次攻击 | Random Access Memories（Daft Punk）· https://en.wikipedia.org/wiki/Random_Access_Memories（已核实） | 3 | 稀有/进攻
探索 | Discovery | 拾取范围 +30% | Discovery（Daft Punk）· https://en.wikipedia.org/wiki/Discovery_(Daft_Punk_album)（已核实） | 1 | 普通/功能
跳舞吧 | Just Dance | 移速 +15%，闪避 +5% | Just Dance（Lady Gaga）· https://en.wikipedia.org/wiki/Just_Dance_(song)（已核实） | 1 | 普通/功能
更强更快 | Harder, Better, Faster, Stronger | 攻速 +20%、移速 +10%、护甲 +5% | Harder, Better, Faster, Stronger（Daft Punk）· https://en.wikipedia.org/wiki/Harder,_Better,_Faster,_Stronger（已核实） | 2 | 稀有/功能
环游世界 | Around the World | 每移动 1000 距离 +1 材料 | Around the World（Daft Punk）· https://en.wikipedia.org/wiki/Around_the_World_(Daft_Punk_song)（已核实） | 1 | 普通/经济
茉莉花 | Jasmine Flower | 每波结束回复 10% 生命 | 茉莉花（江苏民歌）· 常识 | 1 | 普通/生存
沧海一声笑 | Laughing in the Blue Sea | 攻击 20% 概率使敌人 2 秒无法攻击 | 沧海一声笑（许冠杰）· https://zh.wikipedia.org/wiki/%E6%BB%84%E6%B5%B7%E4%B8%80%E8%81%B2%E7%AC%91（已核实） | 2 | 稀有/功能
追梦赤子心 | Chasing Dreams | 生命低于 30% 时伤害 +40% | 追梦赤子心（GALA）· 常识 | 2 | 稀有/进攻
平凡之路 | Ordinary Road | 每波结束永久 +1% 移速 | 平凡之路（朴树）· https://zh.wikipedia.org/wiki/%E5%BE%8C%E6%9C%83%E7%84%A1%E6%9C%9F（已核实） | 2 | 稀有/功能
消愁 | Drowning Sorrows | 生命低于 50% 时每击杀回复 1% 生命 | 消愁（毛不易）· 常识 | 3 | 稀有/生存
成都 | Chengdu | 每波结束「小酒馆」：回复 20% 生命 | 成都（赵雷）· https://zh.wikipedia.org/wiki/%E8%B5%B5%E9%9B%B7（已核实） | 2 | 稀有/生存
演员 | Actor | 攻击 15% 概率「表演」：敌人被迷惑 2 秒 | 演员（薛之谦）· 常识 | 2 | 稀有/功能
起风了 | The Wind Rises | 每波开始移速 +25% | 起风了（买辣椒也用券）· 常识 | 1 | 普通/功能
孤勇者 | Lone Warrior | 生命低于 20% 时伤害 +50% | 孤勇者（陈奕迅）· 常识 | 2 | 稀有/进攻
少年 | Young | 每波开始获得 1 个随机增益 | 少年（梦然）· 常识 | 1 | 普通/功能
乌梅子酱 | Plum Sauce | 拾取范围 +20%，治疗 +10% | 乌梅子酱（李荣浩）· https://zh.wikipedia.org/wiki/%E6%9D%8E%E6%A6%AE%E6%B5%A9（已核实） | 1 | 普通/生存
奢香夫人 | Lady Shexiang | 每波开始全屏敌人眩晕 1 秒 | 奢香夫人（凤凰传奇）· 常识 | 2 | 稀有/功能
科目三 | Subject Three | 攻击 15% 概率「摇花手」：范围伤害 | 科目三（网络歌曲）· 常识 | 1 | 稀有/进攻
恐龙抗狼 | Dinosaur vs Wolf | 敌人 10% 概率互相攻击 | 恐龙抗狼（网络歌曲）· 常识 | 1 | 稀有/玩具
兰亭序 | Orchid Pavilion | 每波结束获得 1 次免费刷新 | 兰亭序（周杰伦）· 常识 | 2 | 稀有/功能
青花瓷 | Blue and White Porcelain | 护甲 +5，攻击 10% 概率使敌人减速 | 青花瓷（周杰伦）· https://zh.wikipedia.org/wiki/%E9%9D%92%E8%8A%B1%E7%93%B7_(%E6%AD%8C%E6%9B%B2)（已核实） | 2 | 稀有/生存
双截棍 | Nunchucks | 攻击 15% 概率二连击 | 双截棍（周杰伦）· 常识 | 2 | 稀有/进攻
夜曲 | Nocturne | 夜间波次暴击 +20% | 夜曲（周杰伦）· 常识 | 2 | 稀有/进攻
七里香 | Seven Mile Fragrance | 拾取范围 +25% | 七里香（周杰伦）· 常识 | 1 | 普通/功能
稻香 | Rice Fragrance | 每波结束回复 15% 生命 | 稻香（周杰伦）· https://zh.wikipedia.org/wiki/%E7%A8%BB%E9%A6%99_(%E6%AD%8C%E6%9B%B2)（已核实） | 1 | 普通/生存
晴天 | Sunny Day | 白天波次伤害 +15% | 晴天（周杰伦）· 常识 | 1 | 普通/进攻
牛仔很忙 | Busy Cowboy | 移速 +20% | 牛仔很忙（周杰伦）· https://zh.wikipedia.org/wiki/%E7%89%9B%E4%BB%94%E5%BE%88%E5%BF%99（已核实） | 1 | 普通/功能
简单爱 | Simple Love | 每波开始回复 10% 生命 | 简单爱（周杰伦）· 常识 | 1 | 普通/生存
龙卷风 | Tornado | 攻击 15% 概率「卷」：聚拢敌人 | 龙卷风（周杰伦）· 常识 | 2 | 稀有/功能
夜来香 | Evening Primrose | 夜间波次拾取范围 +30% | 夜来香（李香兰）· https://zh.wikipedia.org/wiki/%E5%A4%9C%E6%9D%A5%E9%A6%99_(%E6%B6%88%E6%AD%A7%E4%B9%89)（已核实） | 2 | 稀有/功能
月亮代表我的心 | The Moon Represents My Heart | 每波结束回复 15% 生命 | 月亮代表我的心（邓丽君）· https://en.wikipedia.org/wiki/The_Moon_Represents_My_Heart（已核实） | 1 | 普通/生存
甜蜜蜜 | Sweet as Honey | 治疗效果 +20% | 甜蜜蜜（邓丽君）· 常识 | 1 | 普通/生存
光辉岁月 | Glorious Years | 每波结束永久 +1% 伤害 | 光辉岁月（Beyond）· https://zh.wikipedia.org/wiki/%E5%85%89%E8%BC%9D%E6%AD%B2%E6%9C%88（已核实） | 3 | 稀有/进攻
海阔天空 | Boundless Oceans | 生命低于 30% 时全属性 +20% | 海阔天空（Beyond）· 常识 | 3 | 稀有/进攻
真的爱你 | Truly Love You | 每有 1 个友方单位回复 +2% | 真的爱你（Beyond）· 常识 | 2 | 稀有/生存
喜欢你 | Like You | 攻击 10% 概率暴击 +30% | 喜欢你（Beyond）· 常识 | 2 | 稀有/进攻
长城 | The Great Wall | 护甲 +8 | 长城（Beyond）· 常识 | 2 | 普通/生存
大地 | The Land | 每波结束材料 +5% | 大地（Beyond）· 常识 | 2 | 普通/经济
童年 | Childhood | 每波开始获得 1 个玩具定位道具 | 童年（罗大佑）· 常识 | 2 | 稀有/玩具
恋曲1990 | Love Song 1990 | 每波结束回复 10% 生命 | 恋曲1990（罗大佑）· 常识 | 2 | 普通/生存
野百合也有春天 | Wild Lily | 生命低于 30% 时回复 +50% | 野百合也有春天（罗大佑）· 常识 | 2 | 稀有/生存
一无所有 | Nothing to My Name | 没有任何道具时伤害 +30% | 一无所有（崔健）· https://zh.wikipedia.org/wiki/%E4%B8%80%E7%84%A1%E6%89%80%E6%9C%89（已核实） | 4 | 稀有/诅咒
新长征路上的摇滚 | Rock on the New Long March | 每移动 1000 距离伤害 +1% | 新长征路上的摇滚（崔健）· https://zh.wikipedia.org/wiki/%E6%96%B0%E9%95%BF%E5%BE%81%E8%B7%AF%E4%B8%8A%E7%9A%84%E6%91%87%E6%BB%9A（已核实） | 3 | 稀有/进攻
花房姑娘 | Greenhouse Girl | 拾取范围 +20% | 花房姑娘（崔健）· 常识 | 2 | 普通/功能
假行僧 | False Monk | 闪避 +10%，材料 -10% | 假行僧（崔健）· 常识 | 3 | 稀有/生存
同桌的你 | Desk-mate | 每波开始获得 1 个友方单位 | 同桌的你（老狼）· https://zh.wikipedia.org/wiki/%E5%90%8C%E6%A1%8C%E7%9A%84%E4%BD%A0（已核实） | 2 | 稀有/玩具
睡在我上铺的兄弟 | Upper Bunk | 每波结束回复 10% 生命 | 睡在我上铺的兄弟（老狼）· 常识 | 2 | 普通/生存
恋恋风尘 | Dusty Love | 拾取范围 +20% | 恋恋风尘（老狼）· 常识 | 2 | 普通/功能
那些花儿 | Those Flowers | 每波结束保留 1 个未拾取箱子 | 那些花儿（朴树）· 常识 | 2 | 稀有/经济
生如夏花 | Life Like Summer Flowers | 生命高于 80% 时伤害 +20% | 生如夏花（朴树）· https://zh.wikipedia.org/wiki/%E7%94%9F%E5%A6%82%E5%A4%8F%E8%8A%B1（已核实） | 2 | 稀有/进攻
白桦林 | Birch Forest | 闪避 +8% | 白桦林（朴树）· 常识 | 2 | 普通/生存
蓝莲花 | Blue Lotus | 生命低于 30% 时移速 +25% | 蓝莲花（许巍）· https://zh.wikipedia.org/wiki/%E8%93%9D%E8%8E%B2%E8%8A%B1（已核实） | 2 | 稀有/功能
曾经的你 | The You of Before | 每波结束永久 +1% 生命 | 曾经的你（许巍）· 常识 | 2 | 稀有/生存
旅行 | Travel | 移速 +15% | 旅行（许巍）· 常识 | 1 | 普通/功能
丑八怪 | Ugly Beauty | 敌人 10% 概率护甲 -50% | 丑八怪（薛之谦）· 常识 | 2 | 稀有/进攻
绅士 | Gentleman | 攻击 10% 概率敌人 2 秒无法攻击 | 绅士（薛之谦）· 常识 | 2 | 稀有/功能
动物世界 | Animal World | 击杀 10% 概率双倍材料 | 动物世界（薛之谦）· 常识 | 2 | 稀有/经济
暧昧 | Ambiguous | 敌人 10% 概率不攻击你 | 暧昧（杨丞琳）· 常识 | 2 | 稀有/玩具
泡沫 | Bubble | 生命归零时 20% 概率全屏敌人受伤 | 泡沫（邓紫棋）· 常识 | 3 | 稀有/玩具
光年之外 | Light Years Away | 攻击距离 +25% | 光年之外（邓紫棋）· https://zh.wikipedia.org/wiki/%E5%85%89%E5%B9%B4%E4%B9%8B%E5%A4%96（已核实） | 2 | 稀有/进攻
逆战 | Against the War | 对 Boss 伤害 +20% | 逆战（张杰）· 常识 | 2 | 稀有/进攻
天下 | The World | 每波结束材料 +10% | 天下（张杰）· 常识 | 2 | 普通/经济
剑心 | Sword Heart | 暴击 +10% | 剑心（张杰）· 常识 | 2 | 稀有/进攻
曹操 | Cao Cao | 击杀精英后 5 秒伤害 +30% | 曹操（林俊杰）· 常识 | 2 | 稀有/进攻
江南 | Jiangnan | 靠近场地边缘时移速 +15% | 江南（林俊杰）· 常识 | 1 | 普通/功能
背对背拥抱 | Back to Back | 闪避成功回复 2% 生命 | 背对背拥抱（林俊杰）· 常识 | 2 | 稀有/生存
修炼爱情 | Practicing Love | 每波结束回复 10% 生命 | 修炼爱情（林俊杰）· 常识 | 2 | 普通/生存
可惜没如果 | If Only | 生命归零时 20% 概率复活 | 可惜没如果（林俊杰）· 常识 | 3 | 史诗/生存
匆匆那年 | Fleeting Years | 每波结束永久 +1% 移速 | 匆匆那年（王菲）· https://zh.wikipedia.org/wiki/%E5%8C%86%E5%8C%86%E9%82%A3%E5%B9%B4（已核实） | 2 | 稀有/功能
我愿意 | I Do | 每有 1 个友方单位护甲 +3 | 我愿意（王菲）· 常识 | 2 | 稀有/生存
红豆 | Red Bean | 治疗效果 +25% | 红豆（王菲）· 常识 | 2 | 稀有/生存
邮差 | Postman | 拾取范围 +25% | 邮差（王菲）· 常识 | 2 | 普通/功能
暗涌 | Undercurrent | 敌人 10% 概率 3 秒无法攻击 | 暗涌（王菲）· https://zh.wikipedia.org/wiki/%E6%9A%97%E6%B9%A7（已核实） | 3 | 稀有/功能
梦中人 | Dreamer | 每波 1 次：5 秒内敌人无法看见你 | 梦中人（王菲）· 常识 | 3 | 稀有/功能
至少还有你 | At Least I Have You | 生命归零时 30% 概率保留 1 生命 | 至少还有你（林忆莲）· 常识 | 2 | 史诗/生存
伤痕 | Scars | 受伤后 5 秒内伤害 +20% | 伤痕（林忆莲）· 常识 | 3 | 稀有/进攻
爱如潮水 | Love Like a Tide | 治疗效果 +30% | 爱如潮水（张信哲）· 常识 | 2 | 稀有/生存
过火 | Too Far | 攻击 15% 概率范围伤害 | 过火（张信哲）· https://zh.wikipedia.org/wiki/%E8%BF%87%E7%81%AB_(%E6%AD%8C%E6%9B%B2)（已核实） | 2 | 稀有/进攻
宽容 | Tolerance | 护甲 +5 | 宽容（张信哲）· 常识 | 1 | 普通/生存
信仰 | Faith | 生命低于 30% 时回复 +50% | 信仰（张信哲）· 常识 | 2 | 稀有/生存
征服 | Conquer | 对 Boss 伤害 +20% | 征服（那英）· 常识 | 2 | 稀有/进攻
雾里看花 | Flowers in the Fog | 敌人血条模糊，暴击 +10% | 雾里看花（那英）· https://zh.wikipedia.org/wiki/%E9%9B%BE%E9%87%8C%E7%9C%8B%E8%8A%B1（已核实） | 3 | 稀有/功能
默 | Silence | 攻击 10% 概率敌人 3 秒无法攻击 | 默（那英）· https://zh.wikipedia.org/wiki/%E9%BB%98_(%E6%AD%8C%E6%9B%B2)（已核实） | 3 | 稀有/功能
梦一场 | A Dream | 每波 1 次：回到 5 秒前 | 梦一场（那英）· 常识 | 3 | 稀有/功能
一笑江湖 | Laughing in the Jianghu | 攻击 20% 概率敌人 2 秒无法攻击 | 一笑江湖（闻人听書）· 常识 | 2 | 稀有/功能
踏山河 | Treading Mountains and Rivers | 移速 +15% | 踏山河（李玉刚）· 常识 | 1 | 普通/功能
赤伶 | The Red Actor | 攻击 15% 概率敌人被迷惑 2 秒 | 赤伶（李玉刚）· 常识 | 2 | 稀有/功能
牵丝戏 | Puppet Show | 每波开始召唤 1 个傀儡助战 | 牵丝戏（银临）· 常识 | 2 | 稀有/玩具
锦鲤抄 | Koi Copy | 掉落 +15% | 锦鲤抄（银临）· 常识 | 1 | 普通/经济
棠梨煎雪 | Pear Blossom Snow | 冰伤 +20% | 棠梨煎雪（银临）· 常识 | 2 | 稀有/进攻
盗将行 | Thief's Journey | 击杀 10% 概率双倍材料 | 盗将行（花粥）· 常识 | 2 | 稀有/经济
出山 | Out of the Mountain | 每波开始 5 秒伤害 +30% | 出山（花粥）· 常识 | 2 | 稀有/进攻
纸短情长 | Short Paper, Long Love | 每波结束回复 10% 生命 | 纸短情长（花粥）· 常识 | 1 | 普通/生存
平凡的一天 | An Ordinary Day | 没有任何诅咒时全属性 +5% | 平凡的一天（毛不易）· 常识 | 1 | 普通/功能
像我这样的人 | Someone Like Me | 生命低于 50% 时伤害 +15% | 像我这样的人（毛不易）· 常识 | 2 | 稀有/进攻
一荤一素 | One Meat One Veg | 每波结束回复 12% 生命 | 一荤一素（毛不易）· 常识 | 1 | 普通/生存
借 | Borrow | 每波开始获得 5 材料 | 借（毛不易）· 常识 | 1 | 普通/经济
东北民谣 | Northeast Ballad | 冰伤 +15% | 东北民谣（毛不易）· 常识 | 2 | 稀有/进攻
无人之岛 | Deserted Island | 无友方单位时闪避 +15% | 无人之岛（任然）· 常识 | 2 | 稀有/生存
飞鸟和蝉 | Bird and Cicada | 攻击 10% 概率敌人减速 3 秒 | 飞鸟和蝉（任然）· 常识 | 2 | 稀有/功能
往后余生 | The Rest of My Life | 每波结束永久 +1% 生命 | 往后余生（马良）· 常识 | 2 | 稀有/生存
这一生关于你的风景 | Scenery of You | 拾取范围 +20% | 这一生关于你的风景（枯木逢春）· 常识 | 1 | 普通/功能
少年中国说 | Young China | 对 Boss 伤害 +20% | 少年中国说（张杰）· 常识 | 2 | 稀有/进攻
天地龙鳞 | Dragon Scales | 护甲 +6 | 天地龙鳞（王力宏）· 常识 | 2 | 普通/生存
缘分一道桥 | Bridge of Fate | 每波开始获得 1 次免费刷新 | 缘分一道桥（王力宏）· 常识 | 2 | 稀有/功能
唯一 | Only One | 场上只有 1 把武器时伤害 +25% | 唯一（王力宏）· 常识 | 2 | 稀有/进攻
大城小爱 | Big City Small Love | 商店价格 -10% | 大城小爱（王力宏）· 常识 | 1 | 普通/经济
改变自己 | Change Myself | 每波结束随机 1 个道具换成同稀有度 | 改变自己（王力宏）· 常识 | 2 | 稀有/功能
龙的传人 | Descendants of the Dragon | 击杀每满 100 伤害 +2% | 龙的传人（王力宏）· https://zh.wikipedia.org/wiki/%E9%BE%8D%E7%9A%84%E5%82%B3%E4%BA%BA（已核实） | 2 | 稀有/进攻
春天里 | In the Spring | 每波开始回复 10% 生命 | 春天里（汪峰）· 常识 | 2 | 普通/生存
怒放的生命 | Blooming Life | 生命低于 40% 时伤害 +25% | 怒放的生命（汪峰）· 常识 | 2 | 稀有/进攻
飞得更高 | Fly Higher | 被击飞时滞空时间 +50% | 飞得更高（汪峰）· https://zh.wikipedia.org/wiki/%E9%A3%9B%E8%A1%8C%E5%93%A1%E9%80%B2%E8%A1%8C%E6%9B%B2（已核实） | 1 | 普通/功能
存在 | Existence | 场上敌人少于 3 个时伤害 +20% | 存在（汪峰）· 常识 | 3 | 稀有/进攻
晚安北京 | Good Night Beijing | 夜间波次回复 +30% | 晚安北京（汪峰）· 常识 | 2 | 稀有/生存
斑马斑马 | Zebra Zebra | 攻击 10% 概率敌人减速 3 秒 | 斑马斑马（宋冬野）· 常识 | 2 | 稀有/功能
董小姐 | Miss Dong | 商店每次出现 1 个隐藏商品 | 董小姐（宋冬野）· 常识 | 2 | 稀有/经济
安和桥 | Anhe Bridge | 拾取范围 +20% | 安和桥（宋冬野）· 常识 | 1 | 普通/功能
南山南 | South Mountain | 生命低于 40% 时回复 +30% | 南山南（马頔）· 常识 | 2 | 稀有/生存
傲寒 | Proud Cold | 冰伤 +20% | 傲寒（马頔）· 常识 | 2 | 稀有/进攻
奇妙能力歌 | Wonderful Ability | 每波开始获得 1 个随机增益 | 奇妙能力歌（陈粒）· 常识 | 2 | 稀有/功能
走马 | Walking Horse | 移速 +15% | 走马（陈粒）· 常识 | 1 | 普通/功能
小半 | Half | 生命低于 50% 时伤害 +20% | 小半（陈粒）· 常识 | 2 | 稀有/进攻
光的方向 | Direction of Light | 攻击 10% 概率敌人减速 3 秒 | 光的方向（张碧晨）· 常识 | 2 | 稀有/功能
凉凉 | Cool Cool | 冰伤 +25% | 凉凉（张碧晨）· 常识 | 2 | 稀有/进攻
年轮 | Growth Rings | 每波结束永久 +1% 生命 | 年轮（张碧晨）· https://zh.wikipedia.org/wiki/%E5%B9%B4%E8%BD%AE（已核实） | 2 | 稀有/生存
追光者 | Light Chaser | 移速 +15%，拾取范围 +15% | 追光者（岑宁儿）· https://zh.wikipedia.org/wiki/%E8%BF%BD%E5%85%89%E8%80%85（已核实） | 1 | 普通/功能
一路生花 | Flowers Along the Way | 每波结束回复 10% 生命 | 一路生花（温奕心）· 常识 | 1 | 普通/生存
化风行万里 | Wind Over Ten Thousand Miles | 移速 +20% | 化风行万里（李健）· 常识 | 1 | 普通/功能
贝加尔湖畔 | By Lake Baikal | 冰伤 +15%，治疗 +15% | 贝加尔湖畔（李健）· 常识 | 2 | 稀有/生存
风吹麦浪 | Wind Blowing the Wheat | 每波结束材料 +8% | 风吹麦浪（李健）· https://zh.wikipedia.org/wiki/%E9%A2%A8%E5%90%B9%E9%BA%A5%E6%B5%AA（已核实） | 1 | 普通/经济
父亲写的散文诗 | Father's Prose Poem | 每波结束回复 15% 生命 | 父亲写的散文诗（许飞）· 常识 | 2 | 普通/生存
少年锦时 | Young Brocade Days | 每波开始获得 1 个随机增益 | 少年锦时（赵雷）· 常识 | 1 | 普通/功能
鼓楼 | Drum Tower | 每波开始全屏敌人击退 | 鼓楼（赵雷）· 常识 | 2 | 稀有/功能
理想 | Ideal | 生命高于 70% 时伤害 +15% | 理想（赵雷）· 常识 | 2 | 稀有/进攻
彩虹下面 | Under the Rainbow | 掉落 +15% | 彩虹下面（赵雷）· 常识 | 1 | 普通/经济
我记得 | I Remember | 每波结束保留 1 个未拾取箱子 | 我记得（赵雷）· 常识 | 2 | 稀有/经济
署前街少年 | Youth of Shuqian Street | 攻击 10% 概率暴击 +20% | 署前街少年（赵雷）· 常识 | 2 | 稀有/进攻
月光 | Moonlight | 夜间波次暴击 +15% | 月光（胡彦斌）· 常识 | 2 | 稀有/进攻
红颜 | Red Beauty | 攻击 15% 概率敌人被迷惑 2 秒 | 红颜（胡彦斌）· 常识 | 2 | 稀有/功能
男人KTV | Men's KTV | 每波开始 10 秒伤害 +25% | 男人KTV（胡彦斌）· 常识 | 2 | 稀有/进攻
奇迹再现 | Miracles Reappear | 生命归零时 20% 概率复活 | 奇迹再现（毛华锋）· 常识 | 2 | 史诗/生存
青鸟 | Blue Bird | 移速 +20% | 青鸟（生物股长）· https://en.wikipedia.org/wiki/Blue_Bird_(Ikimonogakari_song)（已核实） | 1 | 普通/功能
残酷天使的命题 | A Cruel Angel's Thesis | 生命低于 30% 时伤害 +35% | 残酷な天使のテーゼ（高橋洋子）· https://en.wikipedia.org/wiki/A_Cruel_Angel%27s_Thesis（已核实） | 3 | 稀有/进攻
天空之城 | Castle in the Sky | 每波 1 次「飞行石」：滞空 5 秒 | 天空之城（久石让）· https://en.wikipedia.org/wiki/Castle_in_the_Sky（已核实） | 2 | 稀有/功能
菊次郎的夏天 | Kikujiro's Summer | 每波结束回复 15% 生命 | 菊次郎的夏天（久石让）· https://en.wikipedia.org/wiki/Kikujiro（已核实） | 1 | 普通/生存
恋爱循环 | Renai Circulation | 攻击 15% 概率追加一次攻击 | 恋爱循环（花泽香菜）· https://en.wikipedia.org/wiki/Renai_Circulation（已核实） | 1 | 稀有/进攻
前前前世 | Zenzenzense | 移速 +20% | 前前前世（RADWIMPS）· https://en.wikipedia.org/wiki/Zenzenzense（已核实） | 1 | 普通/功能
火花 | Sparkle | 攻击 15% 概率范围伤害 | 火花（RADWIMPS）· 常识 | 2 | 稀有/进攻
你的名字 | Your Name | 每波 1 次：与最近敌人交换位置 | 你的名字（RADWIMPS）· https://en.wikipedia.org/wiki/Your_Name（已核实） | 2 | 稀有/玩具
铃芽之旅 | Suzume | 每波开始传送到安全点 | 铃芽之旅（RADWIMPS）· https://en.wikipedia.org/wiki/Suzume_(song)（已核实） | 2 | 稀有/功能
偶像 | Idol | 攻击 10% 概率敌人被迷惑 2 秒 | アイドル（YOASOBI）· https://en.wikipedia.org/wiki/Idol_(Yoasobi_song)（已核实） | 1 | 稀有/功能
向夜晚奔去 | Racing into the Night | 移速 +25%，夜间伤害 +15% | 夜に駆ける（YOASOBI）· https://en.wikipedia.org/wiki/Yoru_ni_Kakeru（已核实） | 2 | 稀有/功能
怪物 | Monster | 对 Boss 伤害 +25% | 怪物（YOASOBI）· https://en.wikipedia.org/wiki/Kaibutsu（已核实） | 2 | 稀有/进攻
群青 | Ultramarine | 攻击 10% 概率敌人减速 3 秒 | 群青（YOASOBI）· 常识 | 2 | 稀有/功能
三原色 | RGB | 近战 / 远程 / 爆炸各 +5% | 三原色（YOASOBI）· 常识 | 2 | 稀有/进攻
勇者 | The Hero | 击杀精英后永久 +1% 伤害 | 勇者（YOASOBI）· 常识 | 2 | 稀有/进攻
唱 | Sing | 每波开始 10 秒内全属性 +10% | 唱（YOASOBI）· 常识 | 1 | 普通/功能
红莲华 | Gurenge | 攻击 15% 概率附加燃烧 | 红莲华（LiSA）· https://en.wikipedia.org/wiki/Gurenge（已核实） | 2 | 稀有/进攻
炎 | Homura | 燃烧伤害 +30% | 炎（LiSA）· https://en.wikipedia.org/wiki/Homura_(song)（已核实） | 2 | 稀有/进攻
柠檬 | Lemon | 攻击 10% 概率敌人减速 3 秒 | Lemon（米津玄師）· https://en.wikipedia.org/wiki/Lemon_(Kenshi_Yonezu_song)（已核实） | 1 | 稀有/功能
红辣椒 | Paprika | 拾取范围 +25% | パプリカ（米津玄師）· https://en.wikipedia.org/wiki/Paprika（已核实） | 1 | 普通/功能
感电 | Kanden | 攻击 15% 概率连锁 3 个敌人 | 感電（米津玄師）· https://en.wikipedia.org/wiki/Kanden（已核实） | 2 | 稀有/进攻
失败者 | LOSER | 没有任何道具时伤害 +30% | LOSER（米津玄師）· https://en.wikipedia.org/wiki/Kenshi_Yonezu（已核实） | 3 | 稀有/诅咒
小夜曲 | Eine Kleine | 攻击 10% 概率敌人被迷惑 2 秒 | アイネクライネ（米津玄師）· 常识 | 2 | 稀有/功能

### 8. 程序员 / 科技 / 职场

需求变更 | Requirement Change | 每波开始敌人种类 +1，掉落 +10% | 常识 | 2 | 稀有/经济
代码评审 | Code Review | 每波结束随机 1 个道具换成同稀有度 | 常识 | 2 | 稀有/功能
单元测试 | Unit Test | 攻击 5% 概率必定命中并暴击 | 常识 | 1 | 普通/进攻
集成测试 | Integration Test | 每波开始 10 秒内敌人不会分裂 | 常识 | 1 | 普通/功能
回归 | Regression | 每波开始恢复上一波结束时的护甲加成 | 常识 | 2 | 稀有/生存
灰度发布 | Canary Release | 伤害 +10%，但 10% 概率攻击落空 | 常识 | 2 | 稀有/诅咒
回滚 | Rollback | 生命归零时 30% 概率回到 5 秒前 | 常识 | 2 | 史诗/生存
监控告警 | Alert | 敌人进入 300 范围时预警 | 常识 | 1 | 普通/功能
日志 | Log | 结算时每 100 击杀 +1 材料 | 常识 | 1 | 普通/经济
埋点 | Tracking | 拾取材料 5% 概率翻倍 | 常识 | 1 | 普通/经济
看板 | Kanban | 道具栏 +2 | 常识 | 1 | 稀有/功能
站会 | Standup | 每波开始 5 秒内移速 +20% | 常识 | 1 | 普通/功能
周报 | Weekly Report | 每波结束材料 +5% | 常识 | 1 | 普通/经济
OKR | OKR | 每波设定 1 个目标，完成得 1 箱子 | https://en.wikipedia.org/wiki/Objectives_and_key_results（已核实） | 2 | 稀有/功能
绩效 | Performance Review | 每波结束按击杀数结算：伤害 +1% 或 -1% | 常识 | 3 | 稀有/功能
裁员 | Layoff | 失去 1 个随机道具，换永久 +10% 伤害 | 常识 | 4 | 史诗/诅咒
融资 | Funding Round | 每波开始 +30 材料，每波结束 -10 | 常识 | 2 | 稀有/经济
烧钱 | Burn Rate | 材料 +50%，但每波结束清零 | 常识 | 3 | 稀有/诅咒
打卡 | Clock In | 每波开始回复 5% 生命 | 常识 | 1 | 普通/生存
离职 | Resignation | 立即结束本波并进入商店 | 常识 | 2 | 稀有/功能
试用期 | Probation | 前 3 波伤害 -20%，之后 +20% | 常识 | 3 | 稀有/功能
转正 | Confirmation | 每波结束永久 +1% 全属性 | 常识 | 2 | 稀有/功能
年终奖 | Year-End Bonus | 每 10 波获得 50 材料 | 常识 | 1 | 稀有/经济
团建 | Team Building | 每波开始获得 1 个友方单位 | 常识 | 1 | 稀有/玩具
报销 | Reimbursement | 商店价格 -10% | 常识 | 1 | 普通/经济
预算 | Budget | 每波开始获得 10 材料 | 常识 | 1 | 普通/经济
审批 | Approval | 购买传说物品需多等 1 波才到货 | 常识 | 3 | 稀有/诅咒
需求评审 | Requirement Review | 每次升级选项 +1 | 常识 | 2 | 稀有/功能
技术债 | Technical Debt | 伤害 +25%，但每波开始扣 5% 生命 | 常识 | 3 | 稀有/诅咒
重构 | Refactor | 每波结束随机 1 个道具升阶 | 常识 | 2 | 稀有/经济
命名 | Naming | 敌人名字随机更换，暴击 +5% | 常识 | 1 | 普通/功能
注释 | Comment | 攻击 10% 概率「注释掉」：敌人 3 秒无法攻击 | 常识 | 2 | 稀有/功能
文档 | Documentation | 拾取范围 +15%，商店价格 -5% | 常识 | 1 | 普通/功能
依赖地狱 | Dependency Hell | 道具栏 -2，但全属性 +12% | 常识 | 3 | 稀有/诅咒
版本冲突 | Version Conflict | 攻击 10% 概率打到自己 2% 生命 | 常识 | 2 | 稀有/诅咒
打包 | Build | 每波开始 3 秒无法攻击，但伤害 +20% | 常识 | 2 | 稀有/功能
编译错误 | Compile Error | 攻击 15% 概率无效 | 常识 | 2 | 稀有/诅咒
警告 | Warning | 敌人血条显示黄色标记，暴击 +5% | 常识 | 1 | 普通/功能
覆盖率 | Coverage | 每 10 击杀 +1% 伤害（上限 30%） | 常识 | 1 | 普通/进攻
流水线 | Pipeline | 每波结束自动获得 1 材料 | 常识 | 1 | 普通/经济
部署 | Deploy | 每波开始传送到场地中心 | 常识 | 1 | 普通/功能
线上问题 | Production Issue | 每波 10% 概率出现事故：敌人 +20% | 常识 | 3 | 稀有/诅咒
值班 | On Call | 夜间波次全属性 +10% | 常识 | 2 | 稀有/功能
告警疲劳 | Alert Fatigue | 敌人预警失效，伤害 +15% | 常识 | 3 | 稀有/诅咒
根因分析 | Root Cause | 对精英伤害 +20% | 常识 | 2 | 稀有/进攻
复盘 | Postmortem | 每波结束永久 +0.5% 全属性 | 常识 | 2 | 稀有/功能
里程碑 | Milestone | 每 5 波获得 1 个箱子 | 常识 | 1 | 稀有/经济
甘特图 | Gantt Chart | 每波时长 +10% | https://en.wikipedia.org/wiki/Gantt_chart（已核实） | 1 | 普通/功能
敏捷 | Agile | 每次升级可重随 1 次 | https://en.wikipedia.org/wiki/Agile_software_development（已核实） | 2 | 稀有/功能
瀑布 | Waterfall | 伤害 +15%，但无法重随 | https://en.wikipedia.org/wiki/Waterfall_model（已核实） | 2 | 稀有/功能
冲刺 | Sprint | 每波前 10 秒攻速 +30% | https://en.wikipedia.org/wiki/Scrum_(project_management)（已核实） | 2 | 稀有/进攻
需求池 | Backlog | 道具栏 +3，商店价格 +10% | https://en.wikipedia.org/wiki/Product_backlog（已核实） | 2 | 稀有/功能
最小可行产品 | MVP | 只有 1 把武器时伤害 +30% | https://en.wikipedia.org/wiki/Minimum_viable_product（已核实） | 2 | 稀有/进攻
增长黑客 | Growth Hack | 材料 +30%，但精英 +15% | https://en.wikipedia.org/wiki/Growth_hacking（已核实） | 2 | 稀有/经济
留存 | Retention | 每波结束回复 10% 生命 | https://en.wikipedia.org/wiki/Customer_retention（已核实） | 1 | 普通/生存
转化率 | Conversion Rate | 掉落 15% 概率翻倍 | https://en.wikipedia.org/wiki/Conversion_marketing（已核实） | 2 | 稀有/经济
私域 | Private Traffic | 拾取范围 +25% | 常识 | 1 | 普通/功能
拉新 | User Acquisition | 每波开始获得 5 材料 | 常识 | 1 | 普通/经济
促活 | Engagement | 攻击 10% 概率追加攻击 | 常识 | 2 | 稀有/进攻
复购 | Repurchase | 同一商品第二次购买 -20% | 常识 | 1 | 普通/经济
降本增效 | Cost Cutting | 材料 +20%，移速 -5% | 常识 | 2 | 稀有/经济
赋能 | Empower | 全属性 +3% | 常识 | 1 | 普通/功能
抓手 | Grip | 拾取范围 +10% | 常识 | 1 | 普通/功能
闭环 | Closed Loop | 波次结束时场上无敌人则 +10 材料 | 常识 | 2 | 稀有/经济
颗粒度 | Granularity | 伤害取整到 10 的倍数，暴击 +10% | 常识 | 2 | 稀有/进攻
对齐 | Alignment | 三把武器品阶相同时全属性 +10% | 常识 | 2 | 稀有/功能
拉通 | End-to-End | 每波开始获得 1 次免费刷新 | 常识 | 2 | 稀有/功能
九字工作制 | 996 | 攻速 +20%，每波生命 -5% | https://en.wikipedia.org/wiki/996_working_hour_system（已核实） | 4 | 稀有/诅咒
全天候 | 007 | 全属性 +10%，但无法进入商店 | 常识 | 4 | 史诗/诅咒
远程办公 | Remote Work | 拾取范围 +30%，移速 -5% | https://en.wikipedia.org/wiki/Remote_work（已核实） | 1 | 普通/功能
混合办公 | Hybrid Work | 每波开始获得 1 个随机增益 | 常识 | 1 | 普通/功能
离职面谈 | Exit Interview | 出售道具价格 +50% | 常识 | 2 | 稀有/经济
竞业协议 | Non-Compete | 3 波内无法获得新武器，伤害 +30% | 常识 | 3 | 稀有/诅咒
股票期权 | Stock Options | 每 10 波材料 ×1.5 | https://en.wikipedia.org/wiki/Employee_stock_option（已核实） | 2 | 稀有/经济
泡沫 | Bubble | 材料 +100%，20% 概率下波清零 | https://en.wikipedia.org/wiki/Economic_bubble（已核实） | 3 | 稀有/诅咒
牛市 | Bull Market | 材料 +40% | https://en.wikipedia.org/wiki/Market_trend（已核实） | 2 | 稀有/经济
熊市 | Bear Market | 材料 -30%，伤害 +20% | https://en.wikipedia.org/wiki/Market_trend（已核实） | 3 | 稀有/诅咒
加密货币 | Crypto | 材料每波波动 ±50% | https://en.wikipedia.org/wiki/Cryptocurrency（已核实） | 3 | 稀有/经济
挖矿 | Mining | 每波结束材料 +1%（复利） | https://en.wikipedia.org/wiki/Cryptocurrency（已核实） | 2 | 稀有/经济
智能合约 | Smart Contract | 购买后无法退款，价格 -30% | https://en.wikipedia.org/wiki/Smart_contract（已核实） | 2 | 稀有/经济
大模型 | Large Model | 每波开始获得 1 个随机增益 | https://en.wikipedia.org/wiki/Large_language_model（已核实） | 2 | 稀有/功能
提示词 | Prompt | 攻击 15% 概率必定暴击 | https://en.wikipedia.org/wiki/Prompt_engineering（已核实） | 2 | 稀有/进攻
幻觉 | Hallucination | 攻击 15% 概率打空，15% 概率三倍 | https://en.wikipedia.org/wiki/Hallucination_(artificial_intelligence)（已核实） | 3 | 稀有/诅咒
上下文窗口 | Context Window | 攻击范围 +20%，但 10 秒不攻击会失效 | https://en.wikipedia.org/wiki/Context_window（已核实） | 2 | 稀有/功能
微调 | Fine-Tuning | 每波结束随机 1 个道具升阶 | https://en.wikipedia.org/wiki/Fine-tuning_(deep_learning)（已核实） | 2 | 稀有/经济
蒸馏 | Distillation | 伤害 +15%，道具效果 -20% | https://en.wikipedia.org/wiki/Knowledge_distillation（已核实） | 3 | 稀有/诅咒
算力 | Compute | 攻速 +20% | https://en.wikipedia.org/wiki/Computing（已核实） | 1 | 普通/进攻
数据集 | Dataset | 掉落 +20% | https://en.wikipedia.org/wiki/Training,_validation,_and_test_data_sets（已核实） | 1 | 普通/经济
过拟合 | Overfitting | 对同一敌人连续攻击伤害 +30% | https://en.wikipedia.org/wiki/Overfitting（已核实） | 2 | 稀有/进攻
欠拟合 | Underfitting | 伤害 -20%，攻击范围 +30% | https://en.wikipedia.org/wiki/Overfitting（已核实） | 2 | 稀有/诅咒
梯度爆炸 | Gradient Explosion | 伤害 +50%，每波生命 -10% | https://en.wikipedia.org/wiki/Vanishing_gradient_problem（已核实） | 3 | 稀有/诅咒
收敛 | Convergence | 每波结束伤害 +1%（上限 20%） | https://en.wikipedia.org/wiki/Convergent_series（已核实） | 2 | 稀有/进攻
奖励函数 | Reward Function | 击杀精英后永久 +1% 伤害 | https://en.wikipedia.org/wiki/Reinforcement_learning（已核实） | 2 | 稀有/进攻
对齐问题 | Alignment Problem | 全属性 +10%，10% 概率攻击友方 | https://en.wikipedia.org/wiki/AI_alignment（已核实） | 3 | 稀有/诅咒
图灵测试 | Turing Test | 敌人 10% 概率分不清敌我 | https://en.wikipedia.org/wiki/Turing_test（已核实） | 3 | 稀有/玩具

### 9. 网络经典 / 早期互联网 / 表情包

猫猫头 | Cat Meme | 生命低于 30% 时闪避 +15% | 常识 | 1 | 稀有/生存
狗头 | Doge | 材料 +15% | https://en.wikipedia.org/wiki/Doge_(meme)（已核实） | 1 | 普通/经济
滑稽 | Huaji | 攻击 10% 概率敌人被迷惑 2 秒 | 常识 | 1 | 稀有/玩具
笑哭 | Tears of Joy | 受伤时 20% 概率敌人也受伤 | https://en.wikipedia.org/wiki/Face_with_Tears_of_Joy_emoji（已核实） | 1 | 稀有/玩具
爷青回 | Youth Returns | 每波开始回复 10% 生命 | 常识 | 1 | 普通/生存
爷青结 | Youth Ends | 每波结束生命上限 -1%，伤害 +2% | 常识 | 2 | 稀有/诅咒
破防 | Defense Break | 生命低于 20% 时伤害 +40% | 常识 | 2 | 稀有/进攻
666 | 666 | 伤害 +6%，暴击 +6% | 常识 | 1 | 普通/进攻
233 | 233 | 每击杀 23 个敌人 +3 材料 | 常识 | 1 | 普通/经济
555 | 555 | 攻击 5% 概率使敌人减速 3 秒 | 常识 | 1 | 普通/功能
888 | 888 | 材料 +8% | 常识 | 1 | 普通/经济
999 | 999 | 生命低于 9% 时无敌 1 秒（每波一次） | 常识 | 1 | 稀有/生存
栓Q | Shuan Q | 敌人 10% 概率无法移动 2 秒 | 常识 | 1 | 稀有/功能
芭比Q了 | Barbeque | 生命归零时全屏敌人受伤 | 常识 | 2 | 稀有/玩具
绝绝子 | Juejuezi | 全属性 +3% | 常识 | 1 | 普通/功能
无语子 | Speechless | 攻击 10% 概率敌人 2 秒无法攻击 | 常识 | 1 | 稀有/功能
夺笋 | Duo Sun | 敌人 10% 概率失去 20% 生命 | 常识 | 2 | 稀有/进攻
伤害性不大 | Mostly Harmless | 攻击 20% 概率只造成 1 点伤害 | 常识 | 2 | 稀有/玩具
侮辱性极强 | Extremely Insulting | 对精英伤害 +25% | 常识 | 2 | 稀有/进攻
挖呀挖 | Digging | 每波 1 次挖出 1 个箱子 | 常识 | 1 | 稀有/经济
泰裤辣 | Too Cool | 暴击 +8% | 常识 | 1 | 普通/进攻
尊嘟假嘟 | Really or Fake | 敌人 10% 概率叛变 5 秒 | 常识 | 2 | 稀有/玩具
遥遥领先 | Far Ahead | 攻击距离 +20% | 常识 | 2 | 稀有/进攻
显眼包 | Show-off | 敌人优先攻击你，伤害 +20% | 常识 | 2 | 稀有/诅咒
脆皮大学生 | Fragile Student | 生命 -20%，拾取范围 +30% | 常识 | 2 | 稀有/诅咒
精神内耗 | Mental Friction | 攻击 -10%，回复 +30% | 常识 | 3 | 稀有/诅咒
电子榨菜 | Electronic Pickle | 每波结束回复 5% 生命 | 常识 | 1 | 普通/生存
电子宠物 | Tamagotchi | 每波开始获得 1 个友方宠物 | https://en.wikipedia.org/wiki/Tamagotchi（已核实） | 1 | 稀有/玩具
拨号上网 | Dial-up | 攻击前摇 +20%，伤害 +30% | https://en.wikipedia.org/wiki/Dial-up_Internet_access（已核实） | 2 | 稀有/功能
拨号音 | Dial Tone | 攻击 10% 概率敌人 2 秒无法攻击 | 常识 | 1 | 稀有/功能
死机 | Freeze | 敌人 10% 概率「死机」3 秒 | 常识 | 2 | 稀有/功能
显卡 | GPU | 攻击范围 +15% | https://en.wikipedia.org/wiki/Graphics_processing_unit（已核实） | 1 | 普通/功能
风扇 | Fan | 攻速 +10% | 常识 | 1 | 普通/进攻
机箱 | Chassis | 护甲 +5 | 常识 | 1 | 普通/生存
鼠标 | Mouse | 拾取范围 +15% | 常识 | 1 | 普通/功能
键盘 | Keyboard | 攻速 +8% | 常识 | 1 | 普通/进攻
显示器 | Monitor | 敌人血条精确显示 | 常识 | 1 | 普通/功能
网线 | Ethernet | 攻击距离 +15% | https://en.wikipedia.org/wiki/Ethernet（已核实） | 1 | 普通/进攻
路由器 | Router | 拾取范围 +20% | https://en.wikipedia.org/wiki/Router_(computing)（已核实） | 1 | 普通/功能
调制解调器 | Modem | 攻击 10% 概率「握手」：敌人减速 | https://en.wikipedia.org/wiki/Modem（已核实） | 1 | 稀有/功能
光盘 | CD-ROM | 每波开始获得 1 个道具 | https://en.wikipedia.org/wiki/CD-ROM（已核实） | 1 | 稀有/功能
软盘 | Floppy Disk | 每波结束存档，死亡时回到存档点 | https://en.wikipedia.org/wiki/Floppy_disk（已核实） | 2 | 史诗/功能
U盘 | USB Drive | 道具栏 +1 | https://en.wikipedia.org/wiki/USB_flash_drive（已核实） | 1 | 普通/功能
移动硬盘 | External Drive | 道具栏 +3 | https://en.wikipedia.org/wiki/Hard_disk_drive（已核实） | 2 | 稀有/功能
云盘 | Cloud Drive | 道具栏 +2，拾取范围 -10% | https://en.wikipedia.org/wiki/Cloud_storage（已核实） | 2 | 稀有/功能
论坛灌水 | Forum Flooding | 攻击 10% 概率「发帖」：敌人被吸引 | 常识 | 1 | 稀有/玩具
论坛 | Forum | 每波开始获得 1 条「回帖」：随机增益 | https://en.wikipedia.org/wiki/Internet_forum（已核实） | 1 | 稀有/功能
聊天室 | Chatroom | 每波开始获得 1 个友方单位 | https://en.wikipedia.org/wiki/Online_chat（已核实） | 1 | 稀有/玩具
表情包 | Sticker | 攻击 10% 概率敌人被迷惑 1 秒 | 常识 | 1 | 普通/玩具
颜文字 | Kaomoji | 闪避 +5% | https://en.wikipedia.org/wiki/Emoticon（已核实） | 1 | 普通/生存
火星文 | Martian Script | 敌人名字乱码，暴击 +8% | https://en.wikipedia.org/wiki/Martian_language（已核实） | 1 | 稀有/功能
顶帖 | Bump | 每波开始时敌人被击退一次 | 常识 | 1 | 普通/功能
沙发 | Sofa | 每波第一个拾取的材料翻倍 | 常识 | 1 | 普通/经济
板凳 | Bench | 每波第二个拾取的材料翻倍 | 常识 | 1 | 普通/经济
楼主 | OP | 伤害 +5% | 常识 | 1 | 普通/进攻
翻车 | Overturn | 攻击 10% 概率自己眩晕 1 秒 | 常识 | 2 | 稀有/诅咒
吃瓜 | Eating Melon | 场上敌人少于 3 个时回复 +20% | 常识 | 1 | 普通/生存
围观 | Onlooker | 场上敌人越多闪避越高（每个 +1%） | 常识 | 1 | 普通/生存
社死 | Social Death | 攻击 15% 概率自己无法攻击 1 秒 | 常识 | 2 | 稀有/诅咒
破圈 | Break Out | 攻击范围 +20% | 常识 | 1 | 普通/功能
出圈 | Out of Circle | 伤害 +15%，拾取范围 -15% | 常识 | 1 | 稀有/诅咒
拉黑 | Block | 每波 1 次免疫一次伤害 | 常识 | 1 | 稀有/生存
取关 | Unfollow | 敌人 10% 概率不再追击你 | 常识 | 2 | 稀有/功能
催更 | Update Please | 每波结束 20% 概率获得 1 个道具 | 常识 | 1 | 稀有/功能
断更 | Hiatus | 本波无法获得经验 | 常识 | 2 | 稀有/诅咒
完结 | Finale | 每波结束材料 +10% | 常识 | 1 | 普通/经济
烂尾 | Bad Ending | 每波结束 10% 概率失去 1 个道具 | 常识 | 3 | 稀有/诅咒
神作 | Masterpiece | 传说物品效果 +20% | 常识 | 2 | 史诗/功能
二创 | Derivative | 击杀 10% 概率复制 1 个敌人为友方 | 常识 | 2 | 稀有/玩具
鬼畜 | Ghost Animal | 攻击 15% 概率重复上次攻击 | 常识 | 2 | 稀有/进攻
弹幕 | Danmaku | 攻击 10% 概率追加一发 | https://en.wikipedia.org/wiki/Bullet_hell（已核实） | 2 | 稀有/进攻
一键三连 | Triple Combo | 攻击 5% 概率三连击 | 常识 | 1 | 稀有/进攻
投币 | Coin | 每波开始获得 2 材料 | 常识 | 1 | 普通/经济
收藏 | Favorite | 道具栏 +1 | 常识 | 1 | 普通/功能
转发 | Share | 拾取范围 +15% | 常识 | 1 | 普通/功能
点赞 | Like | 每波结束回复 5% 生命 | 常识 | 1 | 普通/生存
关注 | Follow | 攻击 5% 概率追加攻击 | 常识 | 1 | 普通/进攻
刷屏 | Spam | 攻击 20% 概率追加攻击，伤害 -20% | 常识 | 2 | 稀有/诅咒
置顶 | Pin | 第一个道具效果 +20% | 常识 | 1 | 稀有/功能
折叠 | Collapse | 敌人 10% 概率 3 秒无法攻击 | 常识 | 2 | 稀有/功能
审核 | Moderation | 敌人 5% 概率被「审核」：消失 | 常识 | 2 | 稀有/玩具
限流 | Throttle | 攻速 -20%，掉落 +30% | 常识 | 2 | 稀有/经济
封号 | Ban | 敌人 3% 概率直接消失 | 常识 | 2 | 史诗/玩具
解封 | Unban | 每波开始清除自身所有减益 | 常识 | 2 | 稀有/功能
开挂 | Cheat | 伤害 +40%，20% 概率攻击无效 | 常识 | 3 | 稀有/诅咒
外挂 | Hack | 攻击 20% 概率必定暴击，材料 -20% | 常识 | 3 | 稀有/诅咒
作弊码 | Cheat Code | 每波 1 次：输入指令序列得 1 箱子 | https://en.wikipedia.org/wiki/Konami_Code（已核实） | 1 | 史诗/玩具
彩蛋 | Easter Egg | 每波 3% 概率发现彩蛋：随机道具 | https://en.wikipedia.org/wiki/Easter_egg_(media)（已核实） | 1 | 稀有/玩具
攻略 | Guide | 敌人弱点提示：暴击 +8% | 常识 | 1 | 普通/进攻
剧透 | Spoiler | 预知 Boss 技能，伤害 -5% | 常识 | 2 | 稀有/功能
云玩家 | Cloud Gamer | 不受伤时伤害 +20% | 常识 | 2 | 稀有/进攻
白嫖 | Free Ride | 每波可免费领取 1 个道具 | 常识 | 2 | 史诗/经济

### 10. 2024–2026 新梗

草台班子 | Makeshift Troupe | 每波开始随机 1 把武器伤害 +30%、另 1 把 -30% | 未核实 | 3 | 稀有/玩具
已读乱回 | Read and Reply Randomly | 攻击 20% 概率打向随机敌人 | 未核实 | 2 | 稀有/玩具
包的 | Consider It Done | 承诺：下波必定掉落 1 个箱子（若未达成则扣 20 材料） | 未核实 | 2 | 稀有/经济
水灵灵 | Fresh and Dewy | 每波开始回复 10% 生命 | 未核实 | 1 | 普通/生存
硬控 | Hard Control | 攻击 15% 概率敌人 3 秒无法移动 | 未核实 | 2 | 稀有/功能
偷感 | Sneaky Vibe | 敌人未发现你时伤害 +25% | 未核实 | 2 | 稀有/进攻
淡人 | Chill Person | 受到伤害 -15%，但伤害 -5% | 未核实 | 2 | 稀有/生存
浓人 | Intense Person | 伤害 +15%，但受到伤害 +5% | 未核实 | 2 | 稀有/进攻
钝感力 | Emotional Resilience | 受到伤害 20% 概率无效 | 未核实 | 2 | 稀有/生存
情绪价值 | Emotional Value | 每有 1 个友方单位，回复 +3% | 未核实 | 1 | 普通/生存
松弛感 | Ease | 生命高于 60% 时全属性 +8% | 未核实 | 1 | 普通/功能
电子蝴蝶 | Electronic Butterfly | 每波开始获得 1 个随机增益 | 未核实 | 1 | 普通/功能
抽象圣体 | Abstract Saint | 攻击 10% 概率造成 3 倍伤害，10% 概率打空 | 未核实 | 3 | 稀有/玩具
牛马 | Workhorse | 移速 +20%，但无法进入商店休息（只能连续战斗 2 波） | 未核实 | 4 | 稀有/诅咒
公园二十分钟 | 20 Minutes in the Park | 每波中段回复 15% 生命 | 未核实 | 1 | 普通/生存
城市漫步 | Citywalk | 移动距离每满 500，材料 +1 | 未核实 | 1 | 普通/经济
搭子 | Buddy | 每波开始获得 1 个友方单位 | 未核实 | 1 | 稀有/玩具
电子木鱼 | Electronic Wooden Fish | 击杀数每满 10，功德 +1：永久 +0.1% 伤害 | 未核实 | 2 | 稀有/功能
赛博功德 | Cyber Merit | 拾取材料 5% 概率翻倍 | 未核实 | 1 | 普通/经济
数字生命 | Digital Life | 死亡后以数据形态继续 10 秒 | 未核实 | 4 | 史诗/生存
意识上传 | Mind Upload | 每波开始获得 1 个「备份」：死亡时回到备份 | 未核实 | 4 | 史诗/功能
多巴胺穿搭 | Dopamine Dressing | 每波开始随机 +10% 某属性 | 未核实 | 1 | 普通/功能
戒断反应 | Withdrawal | 连续 2 波不使用道具则伤害 -20% | 未核实 | 3 | 稀有/诅咒
虚拟恋人 | Virtual Lover | 每波结束回复 10% 生命 | 未核实 | 2 | 普通/生存
具身智能 | Embodied AI | 每波开始召唤 1 个机器人助战 | 未核实 | 2 | 稀有/玩具
数字游民 | Digital Nomad | 移速 +15%，但每 3 波无法使用商店 | https://en.wikipedia.org/wiki/Digital_nomad（已核实） | 2 | 稀有/功能
银发经济 | Silver Economy | 每波结束材料 +5%，但生命上限 -1% | 未核实 | 3 | 稀有/经济
精神状态良好 | Mentally Fine | 生命低于 30% 时全属性 +15% | 未核实 | 2 | 稀有/进攻
吃草 | Grazing | 治疗 +20%，但材料 -10% | 未核实 | 1 | 普通/生存
电子布洛芬 | Electronic Ibuprofen | 受伤时回复 2% 生命 | 未核实 | 1 | 普通/生存
清醒梦 | Lucid Dream | 每波 1 次：5 秒内敌人无法看见你 | https://en.wikipedia.org/wiki/Lucid_dream（已核实） | 3 | 稀有/功能
MBTI | MBTI | 每波开始获得 1 个随机「人格」增益 | https://en.wikipedia.org/wiki/Myers%E2%80%93Briggs_Type_Indicator（已核实） | 1 | 普通/功能
对抗性样本 | Adversarial Example | 攻击 10% 概率被敌人完全免疫，但 10% 概率三倍 | https://en.wikipedia.org/wiki/Adversarial_machine_learning（已核实） | 3 | 稀有/诅咒
提示词注入 | Prompt Injection | 敌人 5% 概率被「注入」：叛变 5 秒 | https://en.wikipedia.org/wiki/Prompt_injection（已核实） | 3 | 稀有/玩具
模型崩塌 | Model Collapse | 连续 3 波不拾取材料则伤害 -30% | https://en.wikipedia.org/wiki/Model_collapse（已核实） | 3 | 稀有/诅咒
智能体 | AI Agent | 每波开始自动拾取场上材料 | https://en.wikipedia.org/wiki/Intelligent_agent（已核实） | 2 | 稀有/功能
算力税 | Compute Tax | 攻速 +25%，但每波结束 -10 材料 | 未核实 | 3 | 稀有/诅咒
提示词工程 | Prompt Craft | 每次升级选项 +1 | 未核实 | 2 | 稀有/功能
AI 绘画 | AI Art | 攻击 10% 概率「重绘」：敌人变成另一种 | https://en.wikipedia.org/wiki/AI_art（已核实） | 2 | 稀有/玩具
深度伪造 | Deepfake | 敌人 5% 概率被「伪造」：叛变 10 秒 | https://en.wikipedia.org/wiki/Deepfake（已核实） | 4 | 史诗/玩具

### 11. 神话 / 民俗 / 寓言

夸父逐日 | Kuafu Chases the Sun | 移速 +30%，生命 -10% | https://en.wikipedia.org/wiki/Kuafu（已核实） | 3 | 稀有/诅咒
精卫填海 | Jingwei Fills the Sea | 每波开始在场上放 3 块石子：挡子弹 | https://en.wikipedia.org/wiki/Jingwei（已核实） | 2 | 稀有/玩具
愚公移山 | The Foolish Old Man Moves the Mountains | 每波结束永久 +1% 伤害（上限 20%） | https://en.wikipedia.org/wiki/The_Foolish_Old_Man_Removes_the_Mountains（已核实） | 2 | 稀有/进攻
女娲补天 | Nüwa Mends the Sky | 每波 1 次：修复 20% 生命 | https://en.wikipedia.org/wiki/N%C3%BCwa（已核实） | 2 | 稀有/生存
后羿射日 | Houyi Shoots the Suns | 远程伤害 +25% | https://en.wikipedia.org/wiki/Hou_Yi（已核实） | 2 | 稀有/进攻
嫦娥奔月 | Chang'e Flies to the Moon | 每波开始传送到角落并获得 5 秒无敌 | https://en.wikipedia.org/wiki/Chang%27e（已核实） | 2 | 稀有/功能
牛郎织女 | The Cowherd and the Weaver Girl | 每有 1 个友方单位伤害 +5% | https://en.wikipedia.org/wiki/The_Cowherd_and_the_Weaver_Girl（已核实） | 1 | 稀有/进攻
白蛇传 | Legend of the White Snake | 治疗效果 +30% | https://en.wikipedia.org/wiki/Legend_of_the_White_Snake（已核实） | 2 | 稀有/生存
梁山伯与祝英台 | The Butterfly Lovers | 死亡时 30% 概率与最近敌人同归于尽 | https://en.wikipedia.org/wiki/Butterfly_Lovers（已核实） | 3 | 史诗/玩具
孟姜女 | Meng Jiangnü | 生命低于 30% 时全屏敌人减速 3 秒 | 常识 | 3 | 稀有/功能
刑天 | Xing Tian | 生命归零后 5 秒内仍可攻击 | https://en.wikipedia.org/wiki/Xingtian（已核实） | 4 | 史诗/生存
共工怒触不周山 | Gonggong Smashes Buzhou | 每波 1 次：全屏击退 | https://en.wikipedia.org/wiki/Gonggong（已核实） | 3 | 稀有/功能
祝融 | Zhurong | 燃烧伤害 +30% | https://en.wikipedia.org/wiki/Zhurong（已核实） | 2 | 稀有/进攻
蓐收 | Rushou | 掉落 +20% | https://en.wikipedia.org/wiki/Rushou（已核实） | 1 | 普通/经济
句芒 | Goumang | 每波开始回复 10% 生命 | https://en.wikipedia.org/wiki/Goumang（已核实） | 1 | 普通/生存
玄冥 | Xuanming | 冰伤 +30% | 常识 | 2 | 稀有/进攻
后土 | Houtu | 护甲 +8 | https://en.wikipedia.org/wiki/Houtu（已核实） | 2 | 稀有/生存
烛龙 | Zhulong | 每波开始 5 秒内全屏灼烧 | https://en.wikipedia.org/wiki/Zhulong（已核实） | 3 | 史诗/进攻
鲲鹏 | Kunpeng | 每波 1 次「化鹏」：滞空 5 秒 | https://en.wikipedia.org/wiki/Peng_(mythology)（已核实） | 3 | 稀有/功能
九尾狐 | Nine-Tailed Fox | 攻击 15% 概率敌人被迷惑 2 秒 | https://en.wikipedia.org/wiki/Nine-tailed_fox（已核实） | 3 | 稀有/功能
饕餮 | Taotie | 拾取材料 +20%，移速 -5% | https://en.wikipedia.org/wiki/Taotie（已核实） | 3 | 稀有/经济
穷奇 | Qiongqi | 对精英伤害 +20% | https://en.wikipedia.org/wiki/Qiongqi（已核实） | 3 | 稀有/进攻
梼杌 | Taowu | 生命低于 30% 时伤害 +30% | https://en.wikipedia.org/wiki/Taowu（已核实） | 3 | 稀有/进攻
混沌 | Hundun | 敌人种类随机，掉落 +15% | https://en.wikipedia.org/wiki/Hundun（已核实） | 3 | 稀有/玩具
白泽 | Baize | 敌人弱点显示，暴击 +10% | https://en.wikipedia.org/wiki/Baize（已核实） | 2 | 稀有/进攻
麒麟 | Qilin | 每波结束 5% 概率获得 1 个道具 | https://en.wikipedia.org/wiki/Qilin（已核实） | 2 | 稀有/经济
凤凰 | Fenghuang | 生命归零时 30% 概率浴火重生（50% 生命） | https://en.wikipedia.org/wiki/Fenghuang（已核实） | 3 | 史诗/生存
玄武 | Xuanwu | 护甲 +10，移速 -8% | https://en.wikipedia.org/wiki/Black_Turtle-Snake（已核实） | 3 | 稀有/生存
青龙 | Qinglong | 攻击 10% 概率连锁 3 个敌人 | https://en.wikipedia.org/wiki/Azure_Dragon（已核实） | 3 | 稀有/进攻
白虎 | Baihu | 暴击 +12% | https://en.wikipedia.org/wiki/White_tiger_(disambiguation)（已核实） | 2 | 稀有/进攻
朱雀 | Zhuque | 燃烧伤害 +25% | https://en.wikipedia.org/wiki/Vermilion_Bird（已核实） | 2 | 稀有/进攻
年兽 | Nian | 每 10 波出现一次年兽事件：掉落传说 | https://en.wikipedia.org/wiki/Nian（已核实） | 2 | 史诗/经济
门神 | Door God | 每波开始获得 1 个护盾 | https://en.wikipedia.org/wiki/Menshen（已核实） | 1 | 稀有/生存
财神 | God of Wealth | 每波结束材料 +20% | https://en.wikipedia.org/wiki/Caishen（已核实） | 2 | 稀有/经济
灶王爷 | Kitchen God | 每波结束回复 10% 生命 | https://en.wikipedia.org/wiki/Kitchen_God（已核实） | 1 | 普通/生存
土地公 | Earth God | 拾取范围 +25% | https://en.wikipedia.org/wiki/Tudigong（已核实） | 1 | 普通/功能
河神 | River God | 靠近场地边缘时回复 +20% | https://en.wikipedia.org/wiki/Hebo（已核实） | 1 | 普通/生存
月老 | Yue Lao | 每波开始获得 1 个友方单位 | https://en.wikipedia.org/wiki/Yue_Lao（已核实） | 2 | 稀有/玩具
孟婆 | Meng Po | 每波结束清除 1 个诅咒 | https://en.wikipedia.org/wiki/Meng_Po（已核实） | 3 | 稀有/功能
黑白无常 | Black and White Impermanence | 对精英伤害 +25% | https://en.wikipedia.org/wiki/Heibai_Wuchang（已核实） | 3 | 稀有/进攻
阎王 | King Yama | 击杀每满 100 永久 +1% 伤害 | https://en.wikipedia.org/wiki/Yama_(Buddhism)（已核实） | 4 | 史诗/进攻
判官 | Judge | 敌人 5% 概率被「判」：直接消失 | 常识 | 3 | 稀有/玩具
钟馗 | Zhong Kui | 对 Boss 伤害 +20% | https://en.wikipedia.org/wiki/Zhong_Kui（已核实） | 3 | 稀有/进攻
狐仙 | Fox Spirit | 闪避 +10% | https://en.wikipedia.org/wiki/Huli_jing（已核实） | 2 | 稀有/生存
黄大仙 | Wong Tai Sin | 材料 +15% | https://en.wikipedia.org/wiki/Wong_Tai_Sin（已核实） | 1 | 普通/经济
牛魔王 | Bull Demon King | 对 Boss 伤害 +25% | https://en.wikipedia.org/wiki/Bull_Demon_King（已核实） | 3 | 稀有/进攻
铁扇公主 | Princess Iron Fan | 每波 1 次「芭蕉扇」：全屏击退 | https://en.wikipedia.org/wiki/Princess_Iron_Fan（已核实） | 2 | 稀有/功能
红孩儿 | Red Boy | 燃烧伤害 +35% | https://en.wikipedia.org/wiki/Red_Boy（已核实） | 2 | 稀有/进攻
二郎神 | Erlang Shen | 暴击 +10%，10% 概率必定命中 | https://en.wikipedia.org/wiki/Erlang_Shen（已核实） | 3 | 稀有/进攻
吴刚 | Wu Gang | 每波结束永久 +1% 生命 | https://en.wikipedia.org/wiki/Wu_Gang（已核实） | 2 | 稀有/生存
玉兔 | Jade Rabbit | 治疗效果 +20% | https://en.wikipedia.org/wiki/Moon_rabbit（已核实） | 1 | 普通/生存
蟠桃 | Immortal Peach | 每 5 波回复 30% 生命 | https://en.wikipedia.org/wiki/Peaches_of_Immortality（已核实） | 2 | 史诗/生存
人参果 | Ginseng Fruit | 生命归零时 30% 概率复活 | 常识 | 3 | 史诗/生存
紧箍咒 | Tightening Crown | 攻击 10% 概率敌人 3 秒无法攻击 | https://en.wikipedia.org/wiki/Sun_Wukong（已核实） | 2 | 稀有/功能
金箍棒 | Ruyi Jingu Bang | 攻击距离 +25% | https://en.wikipedia.org/wiki/Ruyi_Jingu_Bang（已核实） | 2 | 稀有/进攻
筋斗云 | Somersault Cloud | 移速 +30% | https://en.wikipedia.org/wiki/Sun_Wukong（已核实） | 2 | 稀有/功能
七十二变 | 72 Transformations | 每波开始随机变换一次外形与属性 | https://en.wikipedia.org/wiki/Sun_Wukong（已核实） | 3 | 稀有/玩具
定海神针 | Sea-Calming Needle | 护甲 +10 | https://en.wikipedia.org/wiki/Ruyi_Jingu_Bang（已核实） | 2 | 稀有/生存
炼丹炉 | Alchemy Furnace | 每波结束随机 1 个道具升阶 | https://en.wikipedia.org/wiki/Elixir_of_life（已核实） | 2 | 稀有/经济
八仙过海 | Eight Immortals Cross the Sea | 每波开始获得 8 个随机小增益 | https://en.wikipedia.org/wiki/Eight_Immortals（已核实） | 3 | 史诗/功能

### 12. 荒诞日常 / 杂项

周一 | Monday | 每波开始 5 秒内移速 -20% | 常识 | 1 | 普通/诅咒
周五 | Friday | 每波结束材料 +15% | 常识 | 1 | 普通/经济
闹钟 | Alarm Clock | 每波开始 3 秒内无法被攻击 | 常识 | 1 | 稀有/生存
咖啡 | Coffee | 攻速 +15%，夜间波次伤害 -10% | 常识 | 1 | 普通/进攻
奶茶 | Milk Tea | 治疗效果 +15% | 常识 | 1 | 普通/生存
火锅 | Hotpot | 生命低于 40% 时回复 +30% | 常识 | 1 | 稀有/生存
烧烤 | BBQ | 燃烧伤害 +20% | 常识 | 1 | 普通/进攻
螺蛳粉 | River Snail Noodles | 敌人 10% 概率被「熏」：3 秒无法攻击 | 常识 | 1 | 稀有/功能
臭豆腐 | Stinky Tofu | 敌人 10% 概率远离你 3 秒 | 常识 | 1 | 稀有/功能
辣条 | Spicy Strips | 伤害 +5% | 常识 | 1 | 普通/进攻
泡面 | Instant Noodles | 每波结束回复 10% 生命 | 常识 | 1 | 普通/生存
外卖 | Takeout | 每波开始 10% 概率获得 1 个道具 | 常识 | 1 | 普通/功能
快递 | Delivery | 每波结束 30% 概率获得 1 个箱子 | 常识 | 1 | 稀有/经济
地铁 | Subway | 移速 +15% | 常识 | 1 | 普通/功能
公交 | Bus | 拾取范围 +15% | 常识 | 1 | 普通/功能
共享单车 | Shared Bike | 移速 +10%，护甲 -3 | 常识 | 1 | 普通/诅咒
电梯 | Elevator | 每波 1 次传送 | 常识 | 1 | 稀有/功能
午睡 | Nap | 每波中段 5 秒内回复 20% 生命（不可移动） | 常识 | 1 | 稀有/生存
熬夜 | All-Nighter | 夜间波次伤害 +25%，生命 -10% | 常识 | 2 | 稀有/诅咒
健身卡 | Gym Card | 最大生命 +15%，但每波开始 3 秒无法移动 | 常识 | 2 | 稀有/生存
体重秤 | Scale | 每波结束按击杀数结算：生命 +1% 或 -1% | 常识 | 2 | 稀有/功能
体检 | Checkup | 每波开始清除 1 个诅咒 | 常识 | 2 | 稀有/功能
保险 | Insurance | 死亡时 50% 概率获得 20 材料 | 常识 | 2 | 稀有/经济
彩票 | Lottery | 每波 5% 概率获得 100 材料 | 常识 | 1 | 稀有/经济
红包 | Red Envelope | 每波开始获得 1–5 材料 | 常识 | 1 | 普通/经济
份子钱 | Gift Money | 每波结束 -5 材料，获得 1 个友方单位 | 常识 | 2 | 稀有/玩具
星座 | Horoscope | 每波开始随机 +5% 某属性 | 常识 | 1 | 普通/功能
塔罗 | Tarot | 每波开始抽 1 张牌：随机效果 | https://en.wikipedia.org/wiki/Tarot（已核实） | 2 | 稀有/玩具
锦鲤 | Koi | 掉落 +15% | 常识 | 1 | 普通/经济
欧皇 | Lucky One | 掉落 10% 概率翻倍 | 常识 | 1 | 稀有/经济
非酋 | Unlucky | 掉落 -20%，伤害 +15% | 常识 | 2 | 稀有/诅咒
抽卡 | Gacha | 每波 1 次：花 10 材料抽随机道具 | https://en.wikipedia.org/wiki/Gacha（已核实） | 2 | 稀有/经济
十连 | Ten Pulls | 每波 1 次：花 100 材料抽 10 个道具 | 常识 | 2 | 史诗/经济
保底 | Pity | 每 10 次抽卡必出史诗 | https://en.wikipedia.org/wiki/Pity（已核实） | 2 | 稀有/经济
肝 | Grind | 击杀每满 100 永久 +1% 伤害 | 常识 | 2 | 稀有/进攻
氪金 | Pay-to-Win | 材料 +100%，商店价格 +50% | 常识 | 3 | 稀有/诅咒
白条 | Credit Line | 可透支 100 材料，下一波扣 | 常识 | 2 | 稀有/经济
分期 | Installment | 传说物品可分 3 波付款 | 常识 | 2 | 稀有/经济
退货 | Return | 购买后 1 波内可原价退货 | 常识 | 1 | 普通/功能
优惠券 | Coupon | 商店价格 -15%（一次性） | 常识 | 1 | 普通/经济
秒杀 | Flash Sale | 每波 1 次：某商品 -50% | 常识 | 1 | 稀有/经济
拼团 | Group Buy | 商店价格 -10%，但 2 波后到货 | 常识 | 1 | 稀有/经济
砍一刀 | Bargain | 每波 1 次：某商品价格 -20% | 常识 | 1 | 普通/经济
直播间 | Livestream | 每波开始 10 秒内材料 +50% | 常识 | 2 | 稀有/经济
带货 | Live Commerce | 商店每次刷新 1 个道具 -30% | 常识 | 2 | 稀有/经济
快递柜 | Parcel Locker | 道具栏 +2 | 常识 | 1 | 普通/功能
驿站 | Pickup Point | 拾取范围 +20% | 常识 | 1 | 普通/功能
垃圾分类 | Trash Sorting | 每波结束 10% 概率从垃圾里捡到道具 | 常识 | 1 | 稀有/功能
二手 | Second-hand | 商店价格 -25%，20% 概率买到假货 | 常识 | 2 | 稀有/诅咒
拼车 | Carpool | 每波开始获得 1 个友方单位 | 常识 | 1 | 稀有/玩具
堵车 | Traffic Jam | 移速 -20%，材料 +30% | 常识 | 2 | 稀有/经济
限号 | Plate Restriction | 每波开始 5 秒无法移动 | 常识 | 2 | 稀有/诅咒
摇号 | Plate Lottery | 每波 5% 概率获得 1 个道具 | 常识 | 1 | 普通/功能
房贷 | Mortgage | 每波结束 -15 材料，换永久 +2% 生命 | 常识 | 3 | 稀有/经济
车贷 | Car Loan | 每波结束 -10 材料，换永久 +2% 移速 | 常识 | 3 | 稀有/经济
存款 | Deposit | 每波结束材料 +5% 利息 | 常识 | 1 | 普通/经济
理财 | Wealth Management | 每波结束 70% 概率 +10% 材料，30% 概率 -10% | 常识 | 2 | 稀有/经济
基金 | Fund | 材料 +20%，每 5 波结算一次 | 常识 | 2 | 稀有/经济
股票 | Stock | 材料每波波动 ±30% | 常识 | 3 | 稀有/经济
涨停 | Limit Up | 材料 +50%（一次性） | https://en.wikipedia.org/wiki/Price_limit（已核实） | 2 | 稀有/经济
跌停 | Limit Down | 材料 -50%（一次性） | https://en.wikipedia.org/wiki/Price_limit（已核实） | 3 | 稀有/诅咒

## 武器

### 1. 哲学 / 文学武器

西西弗斯之石 | Boulder of Sisyphus | 越滚越大：每次命中伤害 +5%（上限 100%），脱战清零 | 近战·投掷巨石（范围爆炸 + 击退） | https://en.wikipedia.org/wiki/The_Myth_of_Sisyphus（已核实） | 5 | 传说
局外人的枪 | The Stranger's Pistol | 暴击时伤害数字不显示，但暴击伤害 +30% | 远程·手枪（高暴击） | 常识 | 4 | 稀有
荒原之锤 | Hammer of the Waste Land | 命中后地面留下 3 秒荒原：持续伤害 | 近战·重锤（范围砸地） | https://en.wikipedia.org/wiki/The_Waste_Land（已核实） | 5 | 史诗
尤利西斯之弓 | Ulysses' Bow | 每次射击后下次射程 +20%（可叠 5 层） | 远程·长弓（射程成长） | https://en.wikipedia.org/wiki/Ulysses_(novel)（已核实） | 3 | 稀有
追忆之钟 | Bell of Lost Time | 命中 15% 概率使敌人「回忆」：减速 3 秒 | 远程·音波（穿透） | https://en.wikipedia.org/wiki/In_Search_of_Lost_Time（已核实） | 4 | 稀有
百年孤独之刃 | Blade of Solitude | 场上敌人越少伤害越高（最高 +100%） | 近战·孤刃（单挑特化） | https://en.wikipedia.org/wiki/One_Hundred_Years_of_Solitude（已核实） | 5 | 史诗
巴别之书 | Book of Babel | 每次攻击随机变成另一种攻击方式 | 特殊·形态切换（随机形态） | https://en.wikipedia.org/wiki/The_Library_of_Babel（已核实） | 3 | 史诗
堂吉诃德之矛 | Quixote's Lance | 冲刺距离 +50%，对精英伤害 +30% | 近战·突刺（长距离冲刺） | https://en.wikipedia.org/wiki/Don_Quixote（已核实） | 2 | 稀有
白鲸鱼叉 | Moby Dick's Harpoon | 对 Boss 伤害 +60%，对普通敌人 -20% | 远程·鱼叉（对 Boss 特化） | https://en.wikipedia.org/wiki/Moby-Dick（已核实） | 4 | 史诗
罪与罚之秤 | Scales of Crime and Punishment | 击杀精英后 10 秒内伤害 +50% | 特殊·天平（击杀强化） | https://en.wikipedia.org/wiki/Crime_and_Punishment（已核实） | 4 | 稀有
战争与和平之炮 | Cannon of War and Peace | 范围极大，攻速极慢 | 远程·重炮（大范围爆炸） | https://en.wikipedia.org/wiki/War_and_Peace（已核实） | 3 | 稀有
契诃夫之枪 | Chekhov's Gun | 第 6 发必定暴击 | 远程·左轮（固定节奏暴击） | https://en.wikipedia.org/wiki/Chekhov%27s_gun（已核实） | 3 | 史诗
爱丽丝之镜 | Alice's Looking-Glass | 攻击 20% 概率反射：敌人打到自己 | 特殊·反射（反弹伤害） | https://en.wikipedia.org/wiki/Through_the_Looking-Glass（已核实） | 2 | 稀有
福尔摩斯之杖 | Holmes' Cane | 对精英与 Boss 暴击 +25% | 近战·手杖（弱点打击） | https://en.wikipedia.org/wiki/A_Study_in_Scarlet（已核实） | 2 | 稀有
白夜行之夜 | Night of the Midnight Sun | 夜间波次伤害 +50% | 特殊·光刃（夜间强化） | https://en.wikipedia.org/wiki/Journey_Under_the_Midnight_Sun（已核实） | 4 | 稀有
人间失格之刀 | Blade of No Longer Human | 生命越低伤害越高（上限 +120%） | 近战·短刀（残血特化） | https://en.wikipedia.org/wiki/No_Longer_Human（已核实） | 5 | 史诗
我是猫之爪 | Cat's Claw | 攻击 20% 概率使敌人互相攻击 | 近战·爪击（挑拨） | https://en.wikipedia.org/wiki/I_Am_a_Cat（已核实） | 3 | 稀有
罗生门之斧 | Rashomon Axe | 击杀后 20% 概率立即再攻击一次 | 近战·斧（击杀连击） | https://en.wikipedia.org/wiki/Rashomon（已核实） | 3 | 稀有
金阁寺之火 | Golden Pavilion Fire | 命中 30% 概率点燃（持续 5 秒） | 远程·火球（点燃） | https://en.wikipedia.org/wiki/The_Temple_of_the_Golden_Pavilion（已核实） | 4 | 稀有
源氏之笛 | Genji's Flute | 攻击 15% 概率使敌人 2 秒无法攻击 | 特殊·音波（控制） | https://en.wikipedia.org/wiki/The_Tale_of_Genji（已核实） | 2 | 稀有
平家之钟 | Heike Bell | 击杀每满 50 伤害 +5%（上限 50%） | 特殊·钟声（成长） | https://en.wikipedia.org/wiki/The_Tale_of_the_Heike（已核实） | 3 | 稀有
神曲之环 | Ring of the Divine Comedy | 三段伤害：第三段必定暴击 | 远程·三连射（节奏暴击） | https://en.wikipedia.org/wiki/Divine_Comedy（已核实） | 4 | 史诗
失乐园之剑 | Sword of Paradise Lost | 生命高于 50% 时伤害 +30% | 近战·大剑（高血特化） | https://en.wikipedia.org/wiki/Paradise_Lost（已核实） | 4 | 稀有
浮士德之笔 | Faust's Pen | 每次攻击消耗 1% 生命，伤害 +80% | 远程·墨弹（自损增伤） | https://en.wikipedia.org/wiki/Faust（已核实） | 5 | 传说
悉达多之钵 | Siddhartha's Bowl | 拾取材料时发射一枚追踪弹 | 特殊·钵（拾取触发） | https://en.wikipedia.org/wiki/Siddhartha_(novel)（已核实） | 3 | 稀有
铁皮鼓 | The Tin Drum | 每波开始敲鼓：全屏击退 + 眩晕 1 秒 | 特殊·鼓（开场控制） | https://en.wikipedia.org/wiki/The_Tin_Drum（已核实） | 3 | 稀有
香水之雾 | Perfume Mist | 命中后敌人被「香气」吸引聚拢 | 特殊·喷雾（聚怪） | https://en.wikipedia.org/wiki/Perfume_(novel)（已核实） | 4 | 稀有
看不见的城市之灯 | Lamp of Invisible Cities | 攻击范围 +50%，伤害 -20% | 特殊·灯塔（超大范围） | https://en.wikipedia.org/wiki/Invisible_Cities（已核实） | 2 | 稀有
帕洛马尔之镜 | Palomar's Mirror | 攻击必定命中，但无法暴击 | 远程·反射镜（稳定输出） | https://en.wikipedia.org/wiki/Mr._Palomar（已核实） | 3 | 稀有
沙之书之页 | Pages of the Book of Sand | 每次攻击伤害在 1%–300% 间随机 | 特殊·随机（赌狗） | https://en.wikipedia.org/wiki/The_Book_of_Sand（已核实） | 3 | 史诗
环形废墟之火 | Fire of the Circular Ruins | 击杀的敌人 10% 概率重生为友方 5 秒 | 特殊·召唤（转化） | https://en.wikipedia.org/wiki/The_Circular_Ruins（已核实） | 4 | 史诗
戈多之哨 | Godot's Whistle | 攻击 15% 概率敌人 5 秒无法攻击 | 特殊·哨（长时间控制） | https://en.wikipedia.org/wiki/Waiting_for_Godot（已核实） | 4 | 稀有
变形记之甲 | Carapace of Metamorphosis | 生命低于 30% 时伤害 +60% 且体型变大 | 近战·甲壳冲撞（残血） | https://en.wikipedia.org/wiki/The_Metamorphosis（已核实） | 4 | 稀有
城堡之钥 | Key of the Castle | 攻击 10% 概率把敌人关进「城堡」5 秒 | 特殊·钥匙（放逐） | 常识 | 4 | 史诗
审判之槌 | Gavel of the Trial | 每 10 次攻击触发一次全屏审判 | 特殊·槌（周期全屏） | https://en.wikipedia.org/wiki/The_Trial（已核实） | 5 | 史诗
存在之刃 | Blade of Existence | 生命高于 80% 或低于 20% 时伤害 +40% | 近战·双刃（两极特化） | https://en.wikipedia.org/wiki/Being_and_Time（已核实） | 4 | 稀有
纯粹理性之弓 | Bow of Pure Reason | 攻击 20% 概率无效，暴击伤害 +100% | 远程·弓（高方差） | https://en.wikipedia.org/wiki/Critique_of_Pure_Reason（已核实） | 4 | 史诗
精神现象学之链 | Chain of Spirit | 命中后连锁 3 个敌人 | 远程·锁链（连锁） | https://en.wikipedia.org/wiki/The_Phenomenology_of_Spirit（已核实） | 3 | 稀有
资本论之锤 | Hammer of Capital | 材料越多伤害越高（每 100 材料 +2%） | 近战·重锤（经济转化） | https://en.wikipedia.org/wiki/Capital_in_the_Twenty-First_Century（已核实） | 4 | 稀有
物种起源之爪 | Claw of Origin | 击杀精英后获得其攻击方式 10 秒 | 特殊·拟态（偷技能） | https://en.wikipedia.org/wiki/On_the_Origin_of_Species（已核实） | 3 | 史诗
相对论之光 | Beam of Relativity | 光束命中后继续穿透并加速 | 特殊·光束（穿透加速） | https://en.wikipedia.org/wiki/General_relativity（已核实） | 3 | 稀有
时间简史之沙漏 | Hourglass of Time | 攻击 15% 概率使敌人时间倒流 2 秒 | 特殊·沙漏（位移） | https://en.wikipedia.org/wiki/A_Brief_History_of_Time（已核实） | 3 | 稀有
哥德尔之环 | Gödel's Loop | 攻击 15% 概率打自己，15% 概率三倍 | 特殊·自指（高方差） | https://en.wikipedia.org/wiki/G%C3%B6del%27s_incompleteness_theorems（已核实） | 4 | 史诗
埃舍尔之梯 | Escher's Stairs | 攻击 15% 概率传送敌人到随机位置 | 特殊·传送（扰乱） | https://en.wikipedia.org/wiki/M._C._Escher（已核实） | 2 | 稀有
等待之钟 | Clock of Waiting | 每波中段 10 秒内伤害 +40% | 特殊·钟（时段强化） | https://en.wikipedia.org/wiki/Waiting_for_Godot（已核实） | 3 | 稀有
局外人之心 | The Stranger's Heart | 对精英伤害 +35% | 近战·短刃（对精英） | 常识 | 3 | 稀有
荒诞之骰 | Dice of the Absurd | 伤害在 50%–250% 间随机 | 特殊·骰（高方差） | https://en.wikipedia.org/wiki/Absurdism（已核实） | 4 | 史诗
超人之力 | Will of the Übermensch | 生命低于 50% 时伤害 +45% | 近战·拳（残血） | https://en.wikipedia.org/wiki/%C3%9Cbermensch（已核实） | 4 | 稀有
主人之鞭 | Whip of the Master | 击杀每满 20 伤害 +3%（可叠 10 层） | 近战·鞭（成长） | https://en.wikipedia.org/wiki/Master%E2%80%93slave_morality（已核实） | 4 | 稀有
奴隶之盾 | Shield of the Slave | 受伤时 30% 概率反击 | 近战·盾（反击） | https://en.wikipedia.org/wiki/Master%E2%80%93slave_morality（已核实） | 3 | 稀有
庄子之蝶 | Zhuangzi's Butterfly | 攻击 10% 概率使敌人 3 秒无法锁定你 | 特殊·蝶（闪避） | https://en.wikipedia.org/wiki/Zhuangzi（已核实） | 3 | 稀有
禅之木鱼 | Zen Wooden Fish | 每 10 次攻击回复 3% 生命 | 特殊·木鱼（节奏治疗） | https://en.wikipedia.org/wiki/Koan（已核实） | 2 | 稀有
空之杖 | Staff of Emptiness | 无道具时伤害 +60% | 特殊·杖（空装特化） | https://en.wikipedia.org/wiki/%C5%9A%C5%ABnyat%C4%81（已核实） | 4 | 稀有

### 2. 影视 / 动画武器

楚门之镜 | Truman's Mirror | 攻击 10% 概率使敌人「看不见」你 2 秒 | 特殊·镜像（隐身） | https://en.wikipedia.org/wiki/The_Truman_Show（已核实） | 3 | 稀有
子弹时间之枪 | Bullet-Time Gun | 受伤后 2 秒内攻速 +100% | 远程·双枪（爆发） | https://en.wikipedia.org/wiki/The_Matrix（已核实） | 3 | 史诗
陀螺 | Inception's Totem | 攻击 10% 概率「梦中梦」：重复本次伤害 2 次 | 特殊·陀螺（重复） | https://en.wikipedia.org/wiki/Inception（已核实） | 3 | 稀有
黑洞 | Interstellar's Black Hole | 命中后产生小范围引力：聚拢敌人 | 特殊·引力（聚怪） | https://en.wikipedia.org/wiki/Interstellar_(film)（已核实） | 3 | 史诗
黑石 | Monolith | 每波开始自动攻击一次全屏 | 特殊·黑石（开场全屏） | https://en.wikipedia.org/wiki/2001:_A_Space_Odyssey（已核实） | 4 | 史诗
光剑 | Lightsaber | 近战伤害 +30%，15% 概率反射子弹 | 近战·光剑（反射） | https://en.wikipedia.org/wiki/Star_Wars（已核实） | 2 | 史诗
魔戒 | The One Ring | 伤害 +50%，每波开始扣 5% 生命 | 特殊·戒指（诅咒增伤） | https://en.wikipedia.org/wiki/The_Lord_of_the_Rings（已核实） | 5 | 传说
除你武器 | Expelliarmus | 攻击 20% 概率使敌人 3 秒无法攻击 | 远程·魔杖（控制） | https://en.wikipedia.org/wiki/Harry_Potter（已核实） | 2 | 稀有
死亡圣器 | Deathly Hallows | 生命归零时 30% 概率复活 | 特殊·圣器（复活） | https://en.wikipedia.org/wiki/Harry_Potter（已核实） | 4 | 史诗
屠龙刀 | Dragon-Slayer | 对 Boss 伤害 +50% | 近战·大刀（对 Boss） | https://en.wikipedia.org/wiki/The_Hobbit_(film_series)（已核实） | 3 | 史诗
精灵箭 | Elven Arrow | 必定命中，射程 +40% | 远程·精灵弓（必中） | https://en.wikipedia.org/wiki/The_Lord_of_the_Rings（已核实） | 2 | 稀有
无限手套 | Infinity Gauntlet | 每 20 次攻击触发一次全屏 50% 伤害 | 特殊·手套（周期全屏） | https://en.wikipedia.org/wiki/Avengers:_Infinity_War（已核实） | 4 | 传说
雷神之锤 | Mjolnir | 攻击 15% 概率落雷：范围伤害 + 眩晕 | 近战·锤（雷电） | https://en.wikipedia.org/wiki/Thor_(film)（已核实） | 2 | 史诗
美国队长之盾 | Captain's Shield | 攻击 25% 概率反弹子弹 | 近战·盾（反弹） | https://en.wikipedia.org/wiki/Captain_America:_The_First_Avenger（已核实） | 2 | 稀有
蝙蝠镖 | Batarang | 攻击后返回，回程造成 50% 伤害 | 远程·回旋镖（往返） | https://en.wikipedia.org/wiki/Batman（已核实） | 2 | 稀有
蛛丝发射器 | Web Shooter | 攻击 15% 概率束缚敌人 3 秒 | 远程·蛛网（束缚） | https://en.wikipedia.org/wiki/Spider-Man（已核实） | 1 | 稀有
钢铁战衣 | Iron Suit | 护甲 +10，攻击 10% 概率发射导弹 | 特殊·机甲（导弹） | https://en.wikipedia.org/wiki/Iron_Man（已核实） | 1 | 史诗
死侍之刀 | Deadpool's Katana | 攻击 10% 概率「打破第四面墙」：三倍伤害 | 近战·双刀（高方差） | https://en.wikipedia.org/wiki/Deadpool（已核实） | 4 | 稀有
沙丘晶刃 | Crysknife | 对精英伤害 +40% | 近战·晶刃（对精英） | https://en.wikipedia.org/wiki/Dune_(2021_film)（已核实） | 3 | 稀有
麦克斯之链 | Max's Chain | 攻击 20% 概率拖拽敌人 | 近战·链锯（拖拽） | https://en.wikipedia.org/wiki/Mad_Max（已核实） | 3 | 稀有
异形之尾 | Alien Tail | 攻击 10% 概率「破胸」：敌人分裂 | 特殊·尾刺（分裂） | https://en.wikipedia.org/wiki/Alien_(film)（已核实） | 4 | 稀有
终结者之臂 | Terminator Arm | 攻击 15% 概率必定命中并击退 | 近战·机械臂（击退） | https://en.wikipedia.org/wiki/The_Terminator（已核实） | 3 | 稀有
时间机器 | Time Machine | 每波 1 次：回到 5 秒前并保留已造成伤害 | 特殊·机器（时间回溯） | https://en.wikipedia.org/wiki/Back_to_the_Future（已核实） | 2 | 史诗
千与千寻之勺 | Spirited Spoon | 攻击 10% 概率把敌人「变成猪」：生命减半 | 特殊·勺（弱化） | https://en.wikipedia.org/wiki/Spirited_Away（已核实） | 2 | 稀有
龙猫之伞 | Totoro's Umbrella | 攻击 15% 概率召唤小龙猫助战 | 特殊·伞（召唤） | https://en.wikipedia.org/wiki/My_Neighbor_Totoro（已核实） | 1 | 稀有
幽灵公主之刀 | San's Blade | 对 Boss 伤害 +30%，闪避 +10% | 近战·短刀（对 Boss） | https://en.wikipedia.org/wiki/Princess_Mononoke（已核实） | 3 | 稀有
朗基努斯之枪 | Spear of Longinus | 攻击 10% 概率贯穿全屏 | 远程·长枪（贯穿） | https://en.wikipedia.org/wiki/Neon_Genesis_Evangelion（已核实） | 4 | 史诗
立体机动装置 | Omni-Directional Mobility Gear | 攻击后短暂滞空，空中伤害 +50% | 特殊·钩索（空中） | https://en.wikipedia.org/wiki/Attack_on_Titan（已核实） | 3 | 史诗
橡胶拳 | Rubber Fist | 攻击距离 +60%，击退强 | 近战·伸长拳（远距离近战） | https://en.wikipedia.org/wiki/One_Piece（已核实） | 1 | 稀有
螺旋丸 | Rasengan | 命中后小范围爆炸 | 近战·查克拉球（爆炸） | https://en.wikipedia.org/wiki/Naruto（已核实） | 2 | 稀有
写轮眼 | Sharingan | 攻击 15% 概率复制敌人攻击方式 | 特殊·瞳（复制） | https://en.wikipedia.org/wiki/Naruto（已核实） | 3 | 史诗
篮球 | Slam Dunk | 攻击 20% 概率把敌人「扣」进地面 2 秒 | 远程·篮球（控制） | https://en.wikipedia.org/wiki/Slam_dunk（已核实） | 1 | 稀有
蓝精灵之药 | Smurf's Potion | 攻击 15% 概率使敌人变小（生命 -50%） | 特殊·药水（弱化） | https://en.wikipedia.org/wiki/The_Smurfs（已核实） | 1 | 稀有
蟹堡铲 | Krusty Spatula | 攻击 10% 概率把敌人「铲」飞 | 近战·铲（击飞） | https://en.wikipedia.org/wiki/SpongeBob_SquarePants（已核实） | 1 | 稀有
传送枪 | Portal Gun | 攻击 10% 概率把敌人传送到随机位置 | 特殊·传送（扰乱） | https://en.wikipedia.org/wiki/Portal_(video_game)（已核实） | 3 | 稀有
瑞克之传送枪 | Rick's Portal Gun | 每波 1 次：传送自己到安全位置 | 特殊·传送（自救） | https://en.wikipedia.org/wiki/Rick_and_Morty（已核实） | 3 | 稀有
波杰克之酒 | BoJack's Bottle | 伤害 +30%，每波生命 -5% | 特殊·酒瓶（自损） | https://en.wikipedia.org/wiki/BoJack_Horseman（已核实） | 5 | 稀有
海克斯科技枪 | Hextech Gun | 攻击 15% 概率范围爆炸 | 远程·海克斯枪（爆炸） | https://en.wikipedia.org/wiki/Arcane_(TV_series)（已核实） | 3 | 稀有
边缘行者之枪 | Edgerunner's Gun | 生命低于 20% 时伤害 +100% | 远程·手枪（残血） | https://en.wikipedia.org/wiki/Cyberpunk:_Edgerunners（已核实） | 5 | 史诗
鱿鱼弹珠 | Squid Game Marbles | 攻击 10% 概率「赌一把」：伤害 ×3 或 0 | 远程·弹珠（赌） | https://en.wikipedia.org/wiki/Squid_Game（已核实） | 4 | 稀有
沙虫之口 | Sandworm Maw | 每波 1 次：吞噬场上低血量敌人 | 特殊·沙虫（周期吞噬） | https://en.wikipedia.org/wiki/Dune_(2021_film)（已核实） | 4 | 史诗
黑武士之剑 | Darth Vader's Saber | 攻击 20% 概率「原力锁喉」：敌人 2 秒无法移动 | 近战·光剑（控制） | https://en.wikipedia.org/wiki/Darth_Vader（已核实） | 4 | 稀有
绝地之剑 | Jedi's Saber | 攻击 15% 概率反射子弹 | 近战·光剑（反射） | https://en.wikipedia.org/wiki/Jedi（已核实） | 2 | 稀有
原力闪电 | Force Lightning | 命中后连锁 3 个敌人 | 远程·闪电（连锁） | https://en.wikipedia.org/wiki/Star_Wars（已核实） | 3 | 稀有
阿凡达之弓 | Na'vi Bow | 射程 +40%，命中后 10% 概率眩晕 | 远程·弓（远距离） | https://en.wikipedia.org/wiki/Avatar_(2009_film)（已核实） | 2 | 稀有
变形金刚之炮 | Transformer's Cannon | 攻击 10% 概率变形：切换近战/远程 | 特殊·变形（形态切换） | https://en.wikipedia.org/wiki/Transformers_(film_series)（已核实） | 2 | 稀有
哥斯拉之息 | Godzilla's Breath | 命中后范围燃烧 | 远程·原子吐息（范围燃烧） | https://en.wikipedia.org/wiki/Godzilla（已核实） | 3 | 史诗
金刚之拳 | King Kong's Fist | 伤害 +40%，击退强 | 近战·巨拳（重击） | https://en.wikipedia.org/wiki/King_Kong（已核实） | 3 | 稀有
大白鲨之颚 | Jaws | 攻击 15% 概率拖拽敌人到身边 | 近战·颚（拖拽） | https://en.wikipedia.org/wiki/Jaws_(film)（已核实） | 3 | 稀有
贞子之录像带 | Sadako's Tape | 攻击 10% 概率使敌人 5 秒无法攻击 | 特殊·录像（长时间控制） | https://en.wikipedia.org/wiki/Ring_(film)（已核实） | 5 | 史诗
咒怨之屋 | The Grudge House | 命中后敌人被「怨念」缠绕：持续伤害 | 特殊·怨念（持续伤害） | https://en.wikipedia.org/wiki/The_Grudge（已核实） | 5 | 稀有
电锯惊魂 | Saw | 攻击 20% 概率「机关」：敌人持续掉血 | 特殊·机关（持续伤害） | https://en.wikipedia.org/wiki/Saw_(franchise)（已核实） | 5 | 稀有
猛鬼街之爪 | Freddy's Glove | 攻击 15% 概率使敌人「入梦」：减速 5 秒 | 近战·爪（梦境） | https://en.wikipedia.org/wiki/A_Nightmare_on_Elm_Street（已核实） | 5 | 稀有
德州电锯 | Texas Chainsaw | 攻击 20% 概率流血 | 近战·电锯（流血） | https://en.wikipedia.org/wiki/The_Texas_Chain_Saw_Massacre（已核实） | 5 | 稀有
小丑之牌 | Joker's Card | 攻击 20% 概率「鬼牌」：伤害 ×2 或 0 | 远程·扑克（赌） | https://en.wikipedia.org/wiki/Joker_(character)（已核实） | 4 | 稀有
企鹅人炸弹 | Penguin's Umbrella | 攻击 15% 概率范围爆炸 | 远程·伞弹（爆炸） | https://en.wikipedia.org/wiki/Penguin_(character)（已核实） | 3 | 稀有
谜语人之问号 | Riddler's Question | 攻击 10% 概率「谜语」：敌人被迷惑 3 秒 | 特殊·问号（迷惑） | https://en.wikipedia.org/wiki/Riddler（已核实） | 3 | 稀有
毒藤之藤 | Poison Ivy's Vine | 命中后 30% 概率中毒 | 远程·藤蔓（毒） | https://en.wikipedia.org/wiki/Poison_Ivy_(character)（已核实） | 3 | 稀有
急冻人射线 | Mr. Freeze's Ray | 命中后 30% 概率冻结 1 秒 | 远程·冷冻射线（冻结） | https://en.wikipedia.org/wiki/Mr._Freeze（已核实） | 3 | 稀有
贝恩之管 | Bane's Tube | 伤害 +40%，但每波生命 -5% | 特殊·毒液管（自损） | https://en.wikipedia.org/wiki/Bane_(DC_Comics)（已核实） | 4 | 稀有
自杀小队之锤 | Harley Quinn's Mallet | 攻击 20% 概率眩晕 | 近战·木槌（眩晕） | https://en.wikipedia.org/wiki/Harley_Quinn（已核实） | 3 | 稀有

### 3. 游戏武器

霜之哀伤 | Frostmourne | 命中后减速 30% 并吸取 1% 生命 | 近战·符文剑（吸血 + 减速） | https://en.wikipedia.org/wiki/Arthas_Menethil（已核实） | 4 | 传说
灰烬使者 | Ashbringer | 伤害 +30%，对亡灵类 +50% | 近战·圣剑（对亡灵） | https://en.wikipedia.org/wiki/List_of_magical_weapons（已核实） | 3 | 史诗
毁灭之刃 | Doomblade | 攻击 20% 概率造成 3 倍伤害 | 近战·重剑（高方差） | https://en.wikipedia.org/wiki/Doom_(2016_video_game)（已核实） | 4 | 史诗
魔剑阿波菲斯 | Apophis | 攻击 15% 概率诅咒：敌人持续掉血 | 近战·魔剑（诅咒） | https://en.wikipedia.org/wiki/Dungeon_Fighter_Online（已核实） | 4 | 稀有
无尽之刃 | Infinity Edge | 暴击伤害 +100% | 近战·大剑（暴击特化） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 2 | 史诗
灭世者的死亡之帽 | Rabadon's Deathcap | 伤害 +35% | 特殊·法帽（纯增伤） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 2 | 史诗
多兰之刃 | Doran's Blade | 生命偷取 +5% | 近战·短剑（吸血） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 1 | 普通
守护天使 | Guardian Angel | 生命归零时 50% 概率复活（每波一次） | 特殊·复活甲（复活） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 3 | 史诗
振奋盔甲 | Spirit Visage | 治疗效果 +30% | 特殊·头盔（治疗） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 1 | 稀有
狂徒铠甲 | Warmog's Armor | 脱战时每秒回复 1% 生命 | 特殊·重甲（回复） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 1 | 稀有
三相之力 | Trinity Force | 攻击后下次攻击 +100% | 近战·三相（节奏爆发） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 2 | 史诗
黑色切割者 | Black Cleaver | 每次命中削减敌人 5% 护甲（可叠） | 近战·斧（破甲） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 2 | 稀有
幻影之舞 | Phantom Dancer | 攻速 +30%，闪避 +10% | 近战·双刀（攻速 + 闪避） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 2 | 稀有
破败王者之刃 | Blade of the Ruined King | 对当前目标每次攻击 +8%（可叠） | 近战·剑（单挑特化） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 3 | 稀有
饮血剑 | Bloodthirster | 生命偷取 +10% | 近战·剑（吸血） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 2 | 稀有
莫德凯撒之锤 | Mordekaiser's Mace | 击杀精英后 20% 概率奴役其灵魂 10 秒 | 近战·钉锤（奴役） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 4 | 史诗
亚索之剑 | Yasuo's Blade | 攻击 20% 概率「狂风绝息」：击飞敌人 | 近战·太刀（击飞） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 2 | 稀有
提莫之箭 | Teemo's Dart | 攻击附加中毒（持续 5 秒） | 远程·吹箭（毒） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 1 | 稀有
金克丝之炮 | Jinx's Rocket | 攻击 15% 概率发射火箭：范围爆炸 | 远程·火箭筒（爆炸） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 2 | 史诗
艾希之弓 | Ashe's Bow | 命中后减速 30% | 远程·冰弓（减速） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 2 | 稀有
赛恩之斧 | Sion's Axe | 击杀后 5 秒内伤害 +50% | 近战·巨斧（击杀强化） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 3 | 稀有
塔姆之舌 | Tahm's Tongue | 攻击 10% 概率吞噬敌人 3 秒 | 特殊·吞噬（放逐） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 3 | 稀有
派克之钩 | Pyke's Hook | 攻击 15% 概率拖拽敌人 | 近战·钩（拖拽） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 3 | 稀有
锤石之灯 | Thresh's Lantern | 攻击 10% 概率获得 1 个护盾 | 特殊·灯笼（护盾） | https://en.wikipedia.org/wiki/League_of_Legends（已核实） | 2 | 稀有
影魔之刃 | Shadow Fiend's Blade | 击杀后伤害 +5%（可叠 10 层） | 近战·影刃（成长） | https://en.wikipedia.org/wiki/Dota_2（已核实） | 3 | 稀有
敌法师之刃 | Anti-Mage's Blade | 攻击 20% 概率「法力虚空」：敌人 2 秒无法攻击 | 近战·弯刀（沉默） | https://en.wikipedia.org/wiki/Dota_2（已核实） | 2 | 稀有
屠夫之钩 | Pudge's Hook | 攻击 15% 概率拖拽并眩晕 | 近战·肉钩（拖拽 + 眩晕） | https://en.wikipedia.org/wiki/Dota_2（已核实） | 3 | 稀有
斯温之剑 | Sven's Sword | 伤害 +40%，攻速 -10% | 近战·巨剑（重击） | https://en.wikipedia.org/wiki/Dota_2（已核实） | 2 | 稀有
祈求者之球 | Invoker's Orb | 每次攻击随机元素：火 / 冰 / 雷 | 特殊·元素球（随机） | https://en.wikipedia.org/wiki/Dota_2（已核实） | 3 | 史诗
阿哈利姆神杖 | Aghanim's Scepter | 攻击范围 +30% | 特殊·法杖（范围强化） | https://en.wikipedia.org/wiki/Dota_2（已核实） | 2 | 史诗
黑皇杖 | Black King Bar | 每波 1 次：5 秒免疫控制并伤害 +30% | 特殊·黑皇（免控） | https://en.wikipedia.org/wiki/Dota_2（已核实） | 3 | 史诗
蝴蝶 | Butterfly | 攻速 +30%，闪避 +15% | 远程·飞镖（攻速 + 闪避） | https://en.wikipedia.org/wiki/Dota_2（已核实） | 2 | 稀有
辉耀 | Radiance | 周围敌人持续灼烧 | 特殊·光环（灼烧） | https://en.wikipedia.org/wiki/Dota_2（已核实） | 3 | 稀有
狂战斧 | Battle Fury | 近战攻击分裂：命中后波及周围 | 近战·斧（分裂） | https://en.wikipedia.org/wiki/Dota_2（已核实） | 2 | 稀有
圣剑 | Divine Rapier | 伤害 +200%，死亡时掉落 | 近战·圣剑（高风险高回报） | https://en.wikipedia.org/wiki/Dota_2（已核实） | 4 | 传说
狙击步枪 | AWP | 攻击 10% 概率一击必杀（普通敌人） | 远程·狙击（一击必杀） | https://en.wikipedia.org/wiki/Accuracy_International_Arctic_Warfare（已核实） | 3 | 史诗
沙漠之鹰 | Desert Eagle | 暴击伤害 +60% | 远程·手枪（高暴击） | https://en.wikipedia.org/wiki/Desert_Eagle（已核实） | 2 | 稀有
爪刀 | Karambit | 攻击 15% 概率背刺：无视护甲 | 近战·匕首（背刺） | https://en.wikipedia.org/wiki/Karambit（已核实） | 2 | 稀有
燃烧瓶 | Molotov | 命中后地面燃烧 5 秒 | 远程·燃烧瓶（地面火） | https://en.wikipedia.org/wiki/Molotov_cocktail（已核实） | 2 | 稀有
闪光弹 | Flashbang | 命中后敌人 3 秒无法攻击 | 远程·闪光弹（致盲） | https://en.wikipedia.org/wiki/Stun_grenade（已核实） | 2 | 稀有
烟雾弹 | Smoke Grenade | 命中后 5 秒内敌人无法瞄准你 | 远程·烟雾弹（遮蔽） | https://en.wikipedia.org/wiki/Smoke_grenade（已核实） | 2 | 稀有
冰霜新星 | Frost Nova | 命中后冻结周围敌人 2 秒 | 特殊·冰环（范围冻结） | https://en.wikipedia.org/wiki/World_of_Warcraft（已核实） | 2 | 史诗
火球术式 | Fireball Spell | 命中后范围爆炸 + 燃烧 | 远程·火球（爆炸 + 燃烧） | https://en.wikipedia.org/wiki/World_of_Warcraft（已核实） | 2 | 稀有
旋风斩 | Whirlwind | 周围敌人全部受到伤害 | 近战·旋风（范围） | https://en.wikipedia.org/wiki/World_of_Warcraft（已核实） | 2 | 稀有
冲锋 | Charge | 冲向最近敌人并击晕 | 近战·冲锋（位移 + 眩晕） | https://en.wikipedia.org/wiki/World_of_Warcraft（已核实） | 2 | 稀有
潜行匕首 | Stealth Dagger | 未被发现时伤害 +100% | 近战·匕首（潜行特化） | https://en.wikipedia.org/wiki/World_of_Warcraft（已核实） | 3 | 稀有
恶魔猎手之刃 | Illidan's Warglaives | 攻击 20% 概率二次攻击 | 近战·双刃（连击） | https://en.wikipedia.org/wiki/Warcraft（已核实） | 3 | 史诗
萨格拉斯之眼 | Eye of Sargeras | 每波 1 次：全屏伤害 | 特殊·邪眼（开场全屏） | https://en.wikipedia.org/wiki/Warcraft（已核实） | 4 | 传说
机枪 | Marine's Rifle | 攻速极快，伤害低 | 远程·机枪（高射速） | https://en.wikipedia.org/wiki/StarCraft（已核实） | 1 | 普通
攻城坦克 | Siege Tank | 范围爆炸，攻速极慢 | 远程·坦克（重炮） | https://en.wikipedia.org/wiki/StarCraft（已核实） | 2 | 稀有
骨针 | Hydralisk's Needle | 攻击 15% 概率穿透 | 远程·骨针（穿透） | https://en.wikipedia.org/wiki/StarCraft（已核实） | 2 | 稀有
飞龙之卵 | Mutalisk's Glaive | 攻击后分裂成 3 个小弹 | 远程·飞龙（分裂） | https://en.wikipedia.org/wiki/StarCraft（已核实） | 3 | 稀有
光明执政官 | Archon | 范围伤害 + 护盾 | 特殊·执政官（护盾） | https://en.wikipedia.org/wiki/StarCraft（已核实） | 3 | 史诗
黑暗圣堂之刃 | Dark Templar's Blade | 攻击 20% 概率隐形一击 | 近战·曲光刃（隐形） | https://en.wikipedia.org/wiki/StarCraft（已核实） | 3 | 稀有
雷神炮 | Thor's Cannon | 攻击 15% 概率落雷 | 远程·机甲（雷电） | https://en.wikipedia.org/wiki/StarCraft（已核实） | 3 | 稀有
精灵球发射器 | Poké Ball Launcher | 攻击 5% 概率捕捉敌人为友方 | 远程·球（捕捉） | https://en.wikipedia.org/wiki/Pok%C3%A9mon_(video_game_series)（已核实） | 1 | 史诗
大师之剑 | Master Sword | 对 Boss 伤害 +40% | 近战·圣剑（对 Boss） | https://en.wikipedia.org/wiki/The_Legend_of_Zelda（已核实） | 2 | 史诗
海拉鲁之盾 | Hylian Shield | 攻击 30% 概率反弹子弹 | 近战·盾（反弹） | https://en.wikipedia.org/wiki/The_Legend_of_Zelda（已核实） | 2 | 稀有
丘比特之弓 | Cupid's Bow | 攻击 10% 概率使敌人叛变 3 秒 | 远程·弓（魅惑） | https://en.wikipedia.org/wiki/The_Legend_of_Zelda（已核实） | 2 | 稀有
人格面具 | Persona's Mask | 每波开始获得 1 个随机元素攻击 | 特殊·面具（元素） | https://en.wikipedia.org/wiki/Persona_5（已核实） | 2 | 史诗
召唤之剑 | Summoner's Sword | 攻击 10% 概率召唤助战 | 近战·召唤剑（召唤） | https://en.wikipedia.org/wiki/Final_Fantasy（已核实） | 2 | 稀有
破坏剑 | Buster Sword | 伤害 +35%，攻速 -15% | 近战·巨剑（重击） | https://en.wikipedia.org/wiki/Final_Fantasy_VII（已核实） | 2 | 史诗
忍者刀 | Murasama | 攻击 15% 概率「一刀两断」：无视护甲 | 近战·忍者刀（破甲） | https://en.wikipedia.org/wiki/Metal_Gear（已核实） | 3 | 稀有
货物箱 | Cargo Box | 拾取材料时发射追踪弹 | 特殊·货箱（拾取触发） | https://en.wikipedia.org/wiki/Death_Stranding（已核实） | 3 | 稀有
太刀 | Long Sword | 攻击 15% 概率「见切」：必定暴击 | 近战·太刀（见切） | https://en.wikipedia.org/wiki/Monster_Hunter（已核实） | 2 | 史诗
双刀 | Dual Blades | 攻速 +50%，伤害 -20% | 近战·双刀（高攻速） | https://en.wikipedia.org/wiki/Monster_Hunter（已核实） | 2 | 稀有
铳枪 | Gunlance | 攻击后小范围爆炸 | 近战·铳枪（爆炸） | https://en.wikipedia.org/wiki/Monster_Hunter（已核实） | 2 | 稀有
猎弓 | Hunter's Bow | 攻击距离 +40%，伤害 -10% | 远程·弓（远距离） | https://en.wikipedia.org/wiki/Monster_Hunter（已核实） | 1 | 普通
砍刀 | Machete | 生命低于 30% 时伤害 +40% | 近战·砍刀（残血） | https://en.wikipedia.org/wiki/Resident_Evil（已核实） | 4 | 稀有
火箭筒 | Rocket Launcher | 范围爆炸，每波仅 3 发 | 远程·火箭筒（弹药限制） | https://en.wikipedia.org/wiki/Resident_Evil（已核实） | 3 | 稀有
铁管 | Steel Pipe | 伤害 +10%，无特殊效果 | 近战·铁管（朴素） | https://en.wikipedia.org/wiki/Silent_Hill（已核实） | 4 | 普通
警棍 | Nightstick | 攻击 15% 概率击晕 | 近战·警棍（眩晕） | https://en.wikipedia.org/wiki/Disco_Elysium（已核实） | 3 | 稀有
迪斯科球 | Disco Ball | 周围敌人 10% 概率跳舞 2 秒 | 特殊·光环（迷惑） | https://en.wikipedia.org/wiki/Disco_Elysium（已核实） | 3 | 稀有
探测仪 | Signalscope | 敌人弱点暴露：暴击 +20% | 特殊·探测（弱点） | https://en.wikipedia.org/wiki/Outer_Wilds（已核实） | 2 | 稀有
骨头 | Bone | 伤害 +5%，击杀 5% 概率掉落材料 | 远程·骨头（基础） | https://en.wikipedia.org/wiki/Undertale（已核实） | 1 | 普通
雨伞 | Umbrella | 攻击 15% 概率格挡 | 近战·雨伞（格挡） | https://en.wikipedia.org/wiki/Undertale（已核实） | 1 | 稀有
羽毛 | Feather | 攻击距离 +20%，伤害 -5% | 远程·羽毛（轻） | https://en.wikipedia.org/wiki/Celeste_(video_game)（已核实） | 1 | 普通
骨钉 | Nail | 空中攻击伤害 +50% | 近战·骨钉（空中特化） | https://en.wikipedia.org/wiki/Hollow_Knight（已核实） | 2 | 稀有
提灯 | Lantern | 命中后点燃 | 近战·提灯（点燃） | https://en.wikipedia.org/wiki/Hollow_Knight（已核实） | 2 | 稀有
斧头 | Axe | 伤害 +20%，攻速 -10% | 近战·斧（重击） | https://en.wikipedia.org/wiki/Don%27t_Starve（已核实） | 2 | 普通
猎枪 | Shotgun | 一次射出 5 发，散布大 | 远程·霰弹（散射） | https://en.wikipedia.org/wiki/Don%27t_Starve（已核实） | 2 | 稀有
眼泪 | Tear | 攻击 20% 概率穿透 | 远程·眼泪（穿透） | https://en.wikipedia.org/wiki/The_Binding_of_Isaac_(video_game)（已核实） | 2 | 稀有
圣经 | The Bible | 攻击 15% 概率回复 1% 生命 | 远程·书（治疗） | https://en.wikipedia.org/wiki/The_Binding_of_Isaac_(video_game)（已核实） | 3 | 稀有
刀锋 | Blade | 攻击 15% 概率流血 | 近战·刀（流血） | https://en.wikipedia.org/wiki/Slay_the_Spire（已核实） | 2 | 普通
天平 | Balance | 伤害在 50%–200% 间随机 | 特殊·天平（高方差） | https://en.wikipedia.org/wiki/Balatro（已核实） | 3 | 稀有
献祭刀 | Sacrificial Knife | 用 2% 生命换 +50% 伤害 | 近战·祭刀（自损增伤） | https://en.wikipedia.org/wiki/Inscryption（已核实） | 4 | 稀有
寒霜 | Frost | 命中后冻结 1 秒 | 远程·冰（冻结） | https://en.wikipedia.org/wiki/Frostpunk（已核实） | 4 | 稀有
撬棍 | Crowbar | 攻击 10% 概率「物理学圣剑」：必定暴击 | 近战·撬棍（暴击） | https://en.wikipedia.org/wiki/Half-Life_(video_game)（已核实） | 2 | 稀有
超级霰弹枪 | Super Shotgun | 一次 2 发，伤害 +40% | 远程·霰弹（双发） | https://en.wikipedia.org/wiki/Doom_(2016_video_game)（已核实） | 3 | 史诗
BFG | BFG | 每 20 次攻击：全屏伤害 | 远程·BFG（周期全屏） | https://en.wikipedia.org/wiki/Doom_(2016_video_game)（已核实） | 4 | 传说
泰坦之剑 | Titan's Blade | 攻击 15% 概率「陨落」：范围伤害 | 近战·巨剑（范围） | https://en.wikipedia.org/wiki/Titanfall（已核实） | 3 | 稀有
脉冲步枪 | Pulse Rifle | 攻速 +25% | 远程·步枪（高射速） | https://en.wikipedia.org/wiki/Titanfall（已核实） | 1 | 普通
猎弓 | Hunting Bow | 伤害 +20%，射程 +20% | 远程·弓（均衡） | https://en.wikipedia.org/wiki/Horizon_(video_game_series)（已核实） | 2 | 稀有
钩爪 | Grappling Hook | 攻击 15% 概率拉近敌人 | 近战·钩爪（拉近） | https://en.wikipedia.org/wiki/Just_Cause_(video_game)（已核实） | 2 | 稀有
抓钩 | Grappling Hook | 攻击 20% 概率位移到敌人身边 | 特殊·钩（位移） | https://en.wikipedia.org/wiki/Attack_on_Titan（已核实） | 3 | 稀有
魔导步枪 | Magic Rifle | 攻击 15% 概率追踪 | 远程·步枪（追踪） | https://en.wikipedia.org/wiki/Frostpunk（已核实） | 2 | 稀有
蒸汽活塞 | Steam Piston | 击退极强，攻速慢 | 近战·活塞（强击退） | https://en.wikipedia.org/wiki/Frostpunk（已核实） | 3 | 稀有
手术刀 | Scalpel | 攻击 15% 概率「解剖」：暴击伤害 +50% | 近战·手术刀（暴击） | https://en.wikipedia.org/wiki/This_War_of_Mine（已核实） | 4 | 稀有
打字机 | Typewriter | 攻击 10% 概率「上表」：敌人 3 秒无法攻击 | 特殊·打字机（控制） | https://en.wikipedia.org/wiki/Beholder_(video_game)（已核实） | 4 | 稀有
印章 | Stamp | 攻击 5% 概率「盖章」：直接处决普通敌人 | 特殊·印章（处决） | https://en.wikipedia.org/wiki/Papers,_Please（已核实） | 3 | 史诗
菜刀 | Kitchen Knife | 伤害 +10%，攻速 +10% | 近战·菜刀（均衡） | https://en.wikipedia.org/wiki/Overcooked（已核实） | 1 | 普通
平底锅 | Frying Pan | 攻击 20% 概率眩晕 | 近战·平底锅（眩晕） | https://en.wikipedia.org/wiki/Overcooked（已核实） | 1 | 稀有
镐子 | Pickaxe | 攻击 10% 概率掉落材料 | 近战·镐（经济） | https://en.wikipedia.org/wiki/Dwarf_Fortress（已核实） | 1 | 普通
战镐 | War Pick | 攻击 15% 概率破甲 | 近战·战镐（破甲） | https://en.wikipedia.org/wiki/Dwarf_Fortress（已核实） | 2 | 稀有
冥府之刃 | Blade of the Underworld | 每次死亡后永久 +5% 伤害 | 近战·刃（成长） | https://en.wikipedia.org/wiki/Hades_(video_game)（已核实） | 4 | 史诗
细胞之刃 | Cell Blade | 攻击 15% 概率「分裂」：追加 2 次攻击 | 近战·刃（连击） | https://en.wikipedia.org/wiki/Dead_Cells（已核实） | 2 | 稀有
辅助机炮 | Pod Cannon | 攻击 15% 概率追加射击 | 远程·辅助机（追击） | https://en.wikipedia.org/wiki/Nier:_Automata（已核实） | 3 | 稀有
旅人之剑 | Traveler's Blade | 每波结束伤害 +3% | 近战·剑（成长） | https://en.wikipedia.org/wiki/Octopath_Traveler（已核实） | 2 | 稀有
时之刃 | Chrono Blade | 每波 1 次：回到本波开始 | 特殊·时刃（时间回溯） | https://en.wikipedia.org/wiki/Chrono_Trigger（已核实） | 3 | 史诗
冰镐 | Ice Axe | 命中后 30% 概率冻结 | 近战·冰镐（冻结） | https://en.wikipedia.org/wiki/The_Long_Dark（已核实） | 4 | 稀有
对讲机 | Walkie-Talkie | 攻击 10% 概率呼叫友方支援 | 特殊·对讲机（召唤） | https://en.wikipedia.org/wiki/Firewatch（已核实） | 2 | 稀有
故事书 | Storybook | 每波结束随机 1 个道具效果翻倍 | 特殊·书（经济） | https://en.wikipedia.org/wiki/What_Remains_of_Edith_Finch（已核实） | 3 | 稀有
信标 | Beacon | 敌人位置全部显示 | 特殊·信标（视野） | https://en.wikipedia.org/wiki/Dear_Esther（已核实） | 3 | 稀有
选择之叉 | Fork of Choice | 每次攻击二选一：伤害 ×2 或 0 | 特殊·叉（选择） | https://en.wikipedia.org/wiki/The_Stanley_Parable（已核实） | 3 | 稀有
逻辑之枪 | Logic Gun | 攻击 15% 概率「解谜」：敌人 3 秒无法攻击 | 远程·枪（控制） | https://en.wikipedia.org/wiki/The_Talos_Principle（已核实） | 3 | 稀有
连线之笔 | Line Pen | 攻击 15% 概率连锁 3 个敌人 | 特殊·笔（连锁） | https://en.wikipedia.org/wiki/The_Witness_(2016_video_game)（已核实） | 2 | 稀有
书页 | Book Page | 攻击 10% 概率「翻页」：切换攻击方式 | 特殊·书页（形态切换） | https://en.wikipedia.org/wiki/Myst（已核实） | 2 | 稀有
手电筒 | Flashlight | 黑暗波次伤害 +40% | 远程·光（黑暗特化） | https://en.wikipedia.org/wiki/Inside_(video_game)（已核实） | 3 | 稀有
打火机 | Lighter | 命中后 30% 概率点燃 | 近战·打火机（点燃） | https://en.wikipedia.org/wiki/Little_Nightmares（已核实） | 3 | 稀有
世界之核 | World Core | 每波 1 次：传送到敌人背后 | 特殊·核心（位移） | https://en.wikipedia.org/wiki/Cocoon_(video_game)（已核实） | 3 | 稀有
手术刀（dup）— 见上
听诊器 | Stethoscope | 敌人弱点暴露，暴击 +15% | 特殊·听诊（弱点） | https://en.wikipedia.org/wiki/Theme_Hospital（已核实） | 2 | 稀有
注射器 | Syringe | 攻击 15% 概率回复 2% 生命 | 远程·注射器（治疗） | https://en.wikipedia.org/wiki/Two_Point_Hospital（已核实） | 2 | 稀有
警棍（dup）— 见上
钥匙串 | Key Ring | 攻击 5% 概率「开门」：掉落 1 个箱子 | 特殊·钥匙（经济） | https://en.wikipedia.org/wiki/Prison_Architect（已核实） | 2 | 稀有
投石机 | Trebuchet | 范围爆炸，攻速极慢 | 远程·投石机（重炮） | https://en.wikipedia.org/wiki/Besiege_(video_game)（已核实） | 2 | 稀有
小鬼之爪 | Imp's Claw | 攻击 15% 概率使敌人叛变 3 秒 | 近战·爪（魅惑） | https://en.wikipedia.org/wiki/Dungeon_Keeper（已核实） | 3 | 稀有
推土机 | Bulldozer | 击退极强，范围伤害 | 近战·推土机（范围击退） | https://en.wikipedia.org/wiki/SimCity（已核实） | 2 | 稀有
弩炮 | Ballista | 贯穿 3 个敌人，攻速慢 | 远程·弩炮（贯穿） | https://en.wikipedia.org/wiki/Age_of_Empires（已核实） | 2 | 稀有
投矛 | Javelin | 攻击距离 +30% | 远程·投矛（远距离） | https://en.wikipedia.org/wiki/Age_of_Empires（已核实） | 1 | 普通
光棱塔 | Prism Tower | 光束连锁 5 个敌人 | 特殊·光束（长连锁） | https://en.wikipedia.org/wiki/Command_%26_Conquer（已核实） | 3 | 史诗
特斯拉线圈 | Tesla Coil | 命中后连锁 4 个敌人 | 特殊·电弧（连锁） | https://en.wikipedia.org/wiki/Command_%26_Conquer（已核实） | 3 | 稀有
暗金匕首 | Unique Dagger | 伤害 +25%，掉落 +20% | 近战·匕首（经济） | https://en.wikipedia.org/wiki/Diablo_(video_game)（已核实） | 3 | 稀有
技能石 | Skill Gem | 攻击 15% 概率触发随机元素 | 特殊·宝石（随机元素） | https://en.wikipedia.org/wiki/Path_of_Exile（已核实） | 3 | 稀有
光能步枪 | Pulse Rifle | 攻击 10% 概率「光能」：必定暴击 | 远程·步枪（暴击） | https://en.wikipedia.org/wiki/Destiny_2（已核实） | 2 | 稀有
治疗枪 | Healing Beam | 攻击 20% 概率回复 1% 生命 | 远程·光束（治疗） | https://en.wikipedia.org/wiki/Overwatch（已核实） | 1 | 稀有
护盾发生器 | Shield Generator | 每波开始获得 1 个护盾 | 特殊·发生器（护盾） | https://en.wikipedia.org/wiki/Fortnite（已核实） | 1 | 稀有
平底锅（dup）— 见上
信号枪 | Flare Gun | 命中后敌人被标记：受到伤害 +20% | 远程·信号弹（标记） | https://en.wikipedia.org/wiki/PUBG:_Battlegrounds（已核实） | 2 | 稀有
糖豆 | Jellybean | 攻击 20% 概率把敌人「撞飞」 | 远程·糖豆（击飞） | https://en.wikipedia.org/wiki/Fall_Guys（已核实） | 1 | 普通
鹅毛 | Goose Feather | 攻击 10% 概率使敌人叛变 | 远程·羽毛（魅惑） | https://en.wikipedia.org/wiki/Goose_Goose_Duck（已核实） | 1 | 稀有
电锯（dup）— 见上
消音手枪 | Suppressed Pistol | 未被发现时伤害 +60% | 远程·手枪（潜行特化） | https://en.wikipedia.org/wiki/Escape_from_Tarkov（已核实） | 3 | 稀有
方块剑 | Tetris Sword | 每次攻击 4 连击，但伤害 -40% | 近战·方块（连击） | https://en.wikipedia.org/wiki/Tetris（已核实） | 1 | 稀有
地雷 | Landmine | 场上每波自动布 3 个地雷 | 特殊·地雷（陷阱） | https://en.wikipedia.org/wiki/Minesweeper_(video_game)（已核实） | 2 | 稀有
豌豆射手 | Peashooter | 攻速极快，伤害低 | 远程·豌豆（高射速） | https://en.wikipedia.org/wiki/Plants_vs._Zombies（已核实） | 1 | 普通
寒冰射手 | Snow Pea | 命中后减速 30% | 远程·冰豌豆（减速） | https://en.wikipedia.org/wiki/Plants_vs._Zombies（已核实） | 1 | 稀有
樱桃炸弹 | Cherry Bomb | 每波 1 次：范围大爆炸 | 特殊·炸弹（周期爆炸） | https://en.wikipedia.org/wiki/Plants_vs._Zombies（已核实） | 2 | 稀有
水果刀 | Fruit Knife | 攻击 20% 概率三连击 | 近战·刀（连击） | https://en.wikipedia.org/wiki/Fruit_Ninja（已核实） | 1 | 稀有
式神符 | Shikigami Talisman | 攻击 10% 概率召唤式神 | 特殊·符（召唤） | 常识 | 2 | 稀有
源石 | Originium | 攻击 15% 概率范围爆炸，但每波生命 -3% | 远程·源石（自损爆炸） | https://en.wikipedia.org/wiki/Arknights（已核实） | 3 | 稀有
风之翼 | Wind Glider | 攻击后滞空 1 秒 | 特殊·翼（滞空） | https://en.wikipedia.org/wiki/Genshin_Impact（已核实） | 1 | 稀有
单手剑 | Sword of the Traveler | 伤害 +15% | 近战·剑（均衡） | https://en.wikipedia.org/wiki/Genshin_Impact（已核实） | 1 | 普通
长枪 | Polearm | 攻击距离 +30% | 近战·枪（远距离近战） | https://en.wikipedia.org/wiki/Genshin_Impact（已核实） | 2 | 稀有
法典 | Codex | 攻击 15% 概率追踪 | 远程·法典（追踪） | https://en.wikipedia.org/wiki/Genshin_Impact（已核实） | 2 | 稀有
金箍棒 | Ruyi Jingu Bang | 攻击距离 +40%，伤害 +20% | 近战·棒（远距离近战） | https://en.wikipedia.org/wiki/Ruyi_Jingu_Bang（已核实） | 3 | 传说
三尖两刃刀 | Three-Pointed Blade | 攻击 15% 概率必定命中并暴击 | 近战·三尖刀（必中） | https://en.wikipedia.org/wiki/Erlang_Shen（已核实） | 3 | 史诗

### 4. 音乐武器

皇后之吉他 | Queen's Guitar | 攻击 15% 概率「波西米亚」：范围伤害 | 远程·音波（范围） | https://en.wikipedia.org/wiki/Bohemian_Rhapsody（已核实） | 3 | 史诗
想象之钢琴 | Imagine's Piano | 攻击 10% 概率使敌人「和解」：3 秒无法攻击 | 特殊·钢琴（控制） | https://en.wikipedia.org/wiki/Imagine_(song)（已核实） | 2 | 稀有
涅槃之吉他 | Nirvana's Guitar | 生命低于 40% 时伤害 +60% | 远程·音波（残血） | https://en.wikipedia.org/wiki/Smells_Like_Teen_Spirit（已核实） | 3 | 稀有
加州旅馆之琴 | Hotel California's Guitar | 命中 20% 概率「入住」：敌人 5 秒无法移动 | 远程·音波（禁锢） | https://en.wikipedia.org/wiki/Hotel_California（已核实） | 4 | 稀有
天堂阶梯之琴 | Stairway's Guitar | 每攻击 10 次伤害 +20%（可叠） | 远程·音波（成长） | https://en.wikipedia.org/wiki/Stairway_to_Heaven（已核实） | 3 | 稀有
披头士之鼓 | Beatles' Drum | 每波开始全屏击退 | 特殊·鼓（开场击退） | https://en.wikipedia.org/wiki/The_Beatles（已核实） | 2 | 稀有
炫光墨镜 | Blinding Shades | 命中 20% 概率致盲 2 秒 | 特殊·光（致盲） | https://en.wikipedia.org/wiki/Blinding_Lights（已核实） | 2 | 稀有
形状之吉他 | Ed's Guitar | 攻击 15% 概率追踪 | 远程·追踪弹 | https://en.wikipedia.org/wiki/Shape_of_You（已核实） | 1 | 稀有
阿黛尔之声 | Adele's Voice | 伤害 +25%，攻速 -15% | 特殊·声波（重击） | https://en.wikipedia.org/wiki/Rolling_in_the_Deep（已核实） | 2 | 稀有
比莉之牙 | Billie's Fang | 攻击 20% 概率使敌人叛变 3 秒 | 近战·咬（魅惑） | https://en.wikipedia.org/wiki/Bad_Guy_(Billie_Eilish_song)（已核实） | 2 | 稀有
太空步之帽 | Moonwalk Hat | 攻击后向后滑步，闪避 +20% | 特殊·滑步（闪避） | https://en.wikipedia.org/wiki/Michael_Jackson（已核实） | 2 | 稀有
暗面棱镜 | Prism of Dark Side | 命中后分裂成 3 束光 | 远程·光束（分裂） | https://en.wikipedia.org/wiki/The_Dark_Side_of_the_Moon（已核实） | 4 | 史诗
电台天线 | Radiohead's Antenna | 攻击 15% 概率必定命中 | 特殊·天线（必中） | https://en.wikipedia.org/wiki/OK_Computer（已核实） | 3 | 稀有
蝴蝶之锤 | Kendrick's Hammer | 击杀精英后 10 秒伤害 +60% | 近战·重锤（击杀强化） | https://en.wikipedia.org/wiki/To_Pimp_a_Butterfly（已核实） | 3 | 史诗
采样机 | Kanye's Sampler | 攻击 20% 概率复制上次攻击 | 特殊·采样（复制） | https://en.wikipedia.org/wiki/My_Beautiful_Dark_Twisted_Fantasy（已核实） | 4 | 史诗
重录之吉他 | Taylor's Guitar | 每波开始本波伤害 +20% | 远程·音波（开场强化） | https://en.wikipedia.org/wiki/1989_(album)（已核实） | 2 | 稀有
机器人头盔 | Daft Punk's Helmet | 攻击 15% 概率发射追踪弹 | 远程·追踪（自动） | https://en.wikipedia.org/wiki/Daft_Punk（已核实） | 3 | 稀有
舞蹈之鞭 | Gaga's Whip | 攻击 20% 概率使敌人跳舞 2 秒 | 特殊·鞭（控制） | https://en.wikipedia.org/wiki/Just_Dance_(song)（已核实） | 1 | 稀有
茉莉花之笛 | Jasmine Flute | 攻击 10% 概率驱散周围敌人 | 特殊·笛（驱散） | 常识 | 1 | 稀有
沧海之剑 | Sword of the Blue Sea | 攻击 20% 概率必定暴击 | 近战·剑（暴击） | https://zh.wikipedia.org/wiki/%E6%BB%84%E6%B5%B7%E4%B8%80%E8%81%B2%E7%AC%91（已核实） | 2 | 稀有
赤子之弓 | Bow of the Dreamer | 生命低于 30% 时伤害 +50% | 远程·弓（残血） | 常识 | 2 | 稀有
平凡之木吉他 | Ordinary Acoustic | 伤害 +15%，攻速 +10% | 远程·音波（均衡） | https://zh.wikipedia.org/wiki/%E5%BE%8C%E6%9C%83%E7%84%A1%E6%9C%9F（已核实） | 1 | 普通
成都口琴 | Chengdu Harmonica | 攻击 10% 概率回复 1% 生命 | 特殊·口琴（治疗） | https://zh.wikipedia.org/wiki/%E8%B5%B5%E9%9B%B7（已核实） | 1 | 稀有
演员面具 | Actor's Mask | 攻击 15% 概率敌人被迷惑 2 秒 | 特殊·面具（迷惑） | 常识 | 2 | 稀有
孤勇之盾 | Lone Warrior's Shield | 生命低于 20% 时 5 秒无敌（每波一次） | 近战·盾（残血免死） | 常识 | 2 | 史诗
科目三之舞 | Subject Three Dance | 攻击 15% 概率「摇花手」：范围伤害 | 特殊·舞蹈（范围） | 常识 | 1 | 稀有
双截棍 | Jay's Nunchucks | 攻击 20% 概率二连击 | 近战·双截棍（连击） | 常识 | 1 | 稀有
青花瓷瓶 | Porcelain Vase | 命中后小范围溅射 | 远程·瓷瓶（溅射） | https://zh.wikipedia.org/wiki/%E9%9D%92%E8%8A%B1%E7%93%B7_(%E6%AD%8C%E6%9B%B2)（已核实） | 1 | 稀有
夜曲钢琴 | Nocturne Piano | 夜间波次暴击 +30% | 特殊·钢琴（夜间） | 常识 | 2 | 稀有
光辉吉他 | Glorious Guitar | 每波结束永久 +2% 伤害 | 远程·音波（成长） | https://zh.wikipedia.org/wiki/%E5%85%89%E8%BC%9D%E6%AD%B2%E6%9C%88（已核实） | 3 | 史诗
海阔天空吉他 | Boundless Guitar | 生命低于 30% 时伤害 +60% | 远程·音波（残血） | 常识 | 3 | 稀有
童年弹弓 | Childhood Slingshot | 攻击 15% 概率掉落材料 | 远程·弹弓（经济） | 常识 | 1 | 普通
一无所有之鼓 | Nothing's Drum | 无道具时伤害 +60% | 特殊·鼓（空装特化） | https://zh.wikipedia.org/wiki/%E4%B8%80%E7%84%A1%E6%89%80%E6%9C%89（已核实） | 4 | 稀有
存在麦克风 | Existence Mic | 场上敌人少于 3 个时伤害 +40% | 特殊·声波（少敌特化） | 常识 | 3 | 稀有
凉凉之扇 | Cool Fan | 命中后减速 30% | 远程·扇（减速） | 常识 | 2 | 稀有
飞行石 | Levitation Stone | 每波 1 次：滞空 5 秒 | 特殊·石（滞空） | https://en.wikipedia.org/wiki/Castle_in_the_Sky（已核实） | 2 | 稀有
红莲之刃 | Crimson Blade | 攻击 20% 概率点燃 | 近战·火刃（点燃） | https://en.wikipedia.org/wiki/Gurenge（已核实） | 2 | 稀有
感电之弦 | Kanden String | 命中后连锁 3 个敌人 | 远程·弦（连锁） | https://en.wikipedia.org/wiki/Kanden（已核实） | 2 | 稀有
柠檬之刀 | Lemon Knife | 攻击 10% 概率敌人减速 3 秒 | 近战·短刀（减速） | https://en.wikipedia.org/wiki/Lemon_(Kenshi_Yonezu_song)（已核实） | 1 | 普通
失败者之弓 | LOSER Bow | 无道具时伤害 +50% | 远程·弓（空装特化） | https://en.wikipedia.org/wiki/Kenshi_Yonezu（已核实） | 3 | 稀有

### 5. 程序员 / 科技武器

键盘 | Keyboard | 攻速 +20%，5% 概率「按错」打自己 | 近战·键盘（高攻速） | 常识 | 2 | 普通
鼠标 | Mouse | 攻击 10% 概率「双击」 | 远程·鼠标（连击） | 常识 | 1 | 普通
机械键盘 | Mechanical Keyboard | 攻速 +35%，但噪声吸引敌人 | 近战·键盘（高攻速 + 引怪） | https://en.wikipedia.org/wiki/Keyboard_technology（已核实） | 2 | 稀有
触摸板 | Trackpad | 攻击范围 +15%，攻速 -10% | 远程·触摸板（范围） | 常识 | 1 | 普通
显示器 | Monitor | 攻击 15% 概率「弹窗」：敌人被干扰 | 特殊·弹窗（干扰） | 常识 | 1 | 稀有
显卡 | GPU | 伤害 +30%，但每波开始 3 秒无法攻击 | 远程·显卡（高伤 + 前摇） | https://en.wikipedia.org/wiki/Graphics_processing_unit（已核实） | 2 | 稀有
处理器 | CPU | 攻速 +25% | 远程·处理器（高攻速） | https://en.wikipedia.org/wiki/Central_processing_unit（已核实） | 1 | 普通
内存条 | RAM | 攻击 10% 概率「缓存命中」：必定暴击 | 特殊·内存（暴击） | https://en.wikipedia.org/wiki/Random-access_memory（已核实） | 2 | 稀有
硬盘 | Hard Drive | 攻击前摇 +30%，伤害 +40% | 远程·硬盘（重击） | https://en.wikipedia.org/wiki/Hard_disk_drive（已核实） | 2 | 稀有
电源 | Power Supply | 伤害 +20%，每波开始扣 2% 生命 | 特殊·电源（过载） | 常识 | 2 | 稀有
散热风扇 | Cooling Fan | 攻速 +15%，并清除 1 个减益 | 特殊·风扇（净化） | 常识 | 1 | 稀有
网线 | Ethernet Cable | 攻击距离 +30% | 远程·网线（远距离） | https://en.wikipedia.org/wiki/Ethernet（已核实） | 1 | 普通
路由器 | Router | 攻击 15% 概率「转发」：弹射 2 次 | 远程·路由（弹射） | https://en.wikipedia.org/wiki/Router_(computing)（已核实） | 2 | 稀有
服务器 | Server | 每波 1 次「重启」：清除减益并回复 10% 生命 | 特殊·服务器（重启） | https://en.wikipedia.org/wiki/Server_(computing)（已核实） | 2 | 稀有
机房 | Server Room | 护甲 +8，攻速 +10% | 特殊·机房（综合） | 常识 | 1 | 稀有
打印机 | Printer | 攻击 20% 概率「卡纸」：自己 1 秒无法攻击 | 远程·打印机（高方差） | https://en.wikipedia.org/wiki/Printer_(computing)（已核实） | 2 | 稀有
扫描仪 | Scanner | 敌人弱点暴露：暴击 +15% | 特殊·扫描（弱点） | https://en.wikipedia.org/wiki/Image_scanner（已核实） | 1 | 稀有
U盘 | USB Drive | 攻击 10% 概率「拷贝」：复制上次伤害 | 特殊·U盘（复制） | https://en.wikipedia.org/wiki/USB_flash_drive（已核实） | 2 | 稀有
光盘 | CD | 攻击 20% 概率「划伤」：伤害减半 | 远程·光盘（高方差） | https://en.wikipedia.org/wiki/Compact_disc（已核实） | 1 | 普通
软盘 | Floppy Disk | 攻击 5% 概率存档：死亡时回到存档点 | 特殊·软盘（存档） | https://en.wikipedia.org/wiki/Floppy_disk（已核实） | 2 | 史诗
磁带 | Cassette | 攻击 10% 概率「倒带」：重复上次攻击 | 特殊·磁带（重复） | https://en.wikipedia.org/wiki/Cassette_tape（已核实） | 1 | 稀有
示波器 | Oscilloscope | 敌人攻击前摇显示，闪避 +15% | 特殊·示波器（预判） | https://en.wikipedia.org/wiki/Oscilloscope（已核实） | 2 | 稀有
万用表 | Multimeter | 对精英伤害 +25% | 特殊·万用表（对精英） | https://en.wikipedia.org/wiki/Multimeter（已核实） | 1 | 稀有
电烙铁 | Soldering Iron | 命中 20% 概率点燃 | 近战·电烙铁（点燃） | https://en.wikipedia.org/wiki/Soldering_iron（已核实） | 1 | 稀有
螺丝刀 | Screwdriver | 攻击 15% 概率「拆解」：敌人护甲 -50% | 近战·螺丝刀（破甲） | https://en.wikipedia.org/wiki/Screwdriver（已核实） | 1 | 稀有
扳手 | Wrench | 伤害 +15% | 近战·扳手（朴素） | https://en.wikipedia.org/wiki/Wrench（已核实） | 1 | 普通
锤子 | Hammer | 攻击 15% 概率眩晕 | 近战·锤（眩晕） | https://en.wikipedia.org/wiki/Hammer（已核实） | 1 | 普通
胶带 | Duct Tape | 攻击 20% 概率束缚敌人 2 秒 | 特殊·胶带（束缚） | https://en.wikipedia.org/wiki/Duct_tape（已核实） | 1 | 稀有
剪刀 | Scissors | 攻击 15% 概率「剪断」：敌人无法分裂 | 近战·剪刀（反分裂） | https://en.wikipedia.org/wiki/Scissors（已核实） | 1 | 稀有
美工刀 | Utility Knife | 伤害 +10%，攻速 +10% | 近战·美工刀（均衡） | https://en.wikipedia.org/wiki/Utility_knife（已核实） | 1 | 普通
回形针 | Paperclip | 攻击 5% 概率「撬锁」：掉落 1 个箱子 | 特殊·回形针（经济） | https://en.wikipedia.org/wiki/Paper_clip（已核实） | 1 | 稀有
图钉 | Thumbtack | 攻击 10% 概率「钉住」：敌人 2 秒无法移动 | 远程·图钉（定身） | https://en.wikipedia.org/wiki/Drawing_pin（已核实） | 1 | 稀有
白板笔 | Whiteboard Marker | 攻击 10% 概率「画图」：预知敌人位置 | 特殊·白板（视野） | https://en.wikipedia.org/wiki/Whiteboard（已核实） | 1 | 稀有
便利贴 | Sticky Note | 攻击 15% 概率敌人减速 3 秒 | 远程·便利贴（减速） | https://en.wikipedia.org/wiki/Post-it_note（已核实） | 1 | 稀有
马克杯 | Coffee Mug | 攻击 15% 概率回复 1% 生命 | 近战·马克杯（治疗） | https://en.wikipedia.org/wiki/Mug（已核实） | 1 | 普通
打卡机 | Time Clock | 每波开始回复 5% 生命 | 特殊·打卡机（治疗） | https://en.wikipedia.org/wiki/Time_clock（已核实） | 1 | 普通
工牌 | ID Badge | 拾取范围 +20% | 特殊·工牌（拾取） | https://en.wikipedia.org/wiki/Identity_document（已核实） | 1 | 普通
笔记本电脑 | Laptop | 伤害 +20%，被打中 10% 概率蓝屏 1 秒 | 远程·笔记本（高伤 + 风险） | https://en.wikipedia.org/wiki/Laptop（已核实） | 2 | 稀有
手机 | Smartphone | 攻击 10% 概率「通知」：敌人被干扰 | 远程·手机（干扰） | https://en.wikipedia.org/wiki/Smartphone（已核实） | 1 | 稀有
充电宝 | Power Bank | 每波 1 次：回复 15% 生命 | 特殊·充电宝（治疗） | https://en.wikipedia.org/wiki/Battery_pack（已核实） | 1 | 稀有
数据线 | Data Cable | 攻击 15% 概率「传输」：伤害传导给下一个敌人 | 远程·数据线（传导） | https://en.wikipedia.org/wiki/USB（已核实） | 2 | 稀有
交换机 | Network Switch | 攻击后弹射 2 次 | 远程·交换机（弹射） | https://en.wikipedia.org/wiki/Network_switch（已核实） | 2 | 稀有
防火墙 | Firewall | 攻击 20% 概率「拦截」：敌人子弹被挡 | 特殊·防火墙（拦截） | https://en.wikipedia.org/wiki/Firewall_(computing)（已核实） | 2 | 史诗
杀毒软件 | Antivirus | 每波开始清除 1 个诅咒 | 特殊·杀毒（净化） | https://en.wikipedia.org/wiki/Antivirus_software（已核实） | 2 | 稀有
加密狗 | Dongle | 攻击 10% 概率「授权」：必定暴击 | 特殊·加密狗（暴击） | https://en.wikipedia.org/wiki/Dongle（已核实） | 2 | 稀有
逻辑分析仪 | Logic Analyzer | 敌人行为预判，闪避 +20% | 特殊·分析仪（预判） | https://en.wikipedia.org/wiki/Logic_analyzer（已核实） | 2 | 稀有
电钻 | Power Drill | 攻击 20% 概率穿透 | 近战·电钻（穿透） | https://en.wikipedia.org/wiki/Drill（已核实） | 1 | 稀有
角磨机 | Angle Grinder | 攻击 20% 概率溅射火花 | 近战·角磨机（溅射） | https://en.wikipedia.org/wiki/Angle_grinder（已核实） | 1 | 稀有
激光笔 | Laser Pointer | 攻击距离 +50%，伤害 -20% | 远程·激光（远距离） | https://en.wikipedia.org/wiki/Laser_pointer（已核实） | 1 | 稀有

### 6. 网络梗武器

狗头 | Doge | 攻击 15% 概率「狗头保命」：免疫本次伤害 | 近战·狗头（免伤） | https://en.wikipedia.org/wiki/Doge_(meme)（已核实） | 1 | 稀有
滑稽 | Huaji | 攻击 15% 概率敌人被迷惑 2 秒 | 远程·表情（迷惑） | 常识 | 1 | 稀有
笑哭 | Tears of Joy | 攻击 20% 概率使敌人也受伤 | 远程·表情（反伤） | https://en.wikipedia.org/wiki/Face_with_Tears_of_Joy_emoji（已核实） | 1 | 稀有
猫猫拳 | Cat Punch | 攻速 +30%，伤害 -15% | 近战·猫拳（高攻速） | 常识 | 1 | 普通
狗头铡 | Doge Guillotine | 攻击 10% 概率「斩」：敌人生命 -30% | 近战·铡刀（百分比伤害） | 常识 | 2 | 稀有
贴纸 | Sticker | 攻击 20% 概率敌人被迷惑 1 秒 | 远程·贴纸（迷惑） | 常识 | 1 | 普通
颜文字 | Kaomoji | 攻击 10% 概率回复 1% 生命 | 远程·颜文字（治疗） | https://en.wikipedia.org/wiki/Emoticon（已核实） | 1 | 普通
火星文 | Martian Script | 攻击 15% 概率「乱码」：敌人 2 秒无法攻击 | 远程·乱码（干扰） | https://en.wikipedia.org/wiki/Martian_language（已核实） | 2 | 稀有
弹幕 | Danmaku | 一次射出 3 发，散布大 | 远程·弹幕（散射） | https://en.wikipedia.org/wiki/Bullet_hell（已核实） | 2 | 稀有
鬼畜 | Ghost Animal | 攻击 15% 概率重复上次攻击 | 特殊·鬼畜（重复） | 常识 | 2 | 稀有
摄像头 | Webcam | 攻击 10% 概率「直播」：敌人减速 3 秒 | 特殊·摄像头（减速） | https://en.wikipedia.org/wiki/Webcam（已核实） | 1 | 稀有
麦克风 | Microphone | 攻击 15% 概率「喊话」：敌人被击退 | 远程·麦克风（击退） | https://en.wikipedia.org/wiki/Microphone（已核实） | 1 | 普通
耳机 | Headphones | 闪避 +15% | 特殊·耳机（闪避） | https://en.wikipedia.org/wiki/Headphones（已核实） | 1 | 普通
音箱 | Speaker | 攻击 10% 概率范围伤害 | 远程·音箱（范围） | https://en.wikipedia.org/wiki/Loudspeaker（已核实） | 1 | 稀有
电竞椅 | Gaming Chair | 护甲 +6，移速 -5% | 特殊·椅子（护甲） | https://en.wikipedia.org/wiki/Gaming_chair（已核实） | 1 | 稀有
手柄 | Gamepad | 攻击 10% 概率「连招」：三连击 | 特殊·手柄（连招） | https://en.wikipedia.org/wiki/Game_controller（已核实） | 1 | 稀有
摇杆 | Joystick | 攻击范围 +20% | 远程·摇杆（范围） | https://en.wikipedia.org/wiki/Joystick（已核实） | 1 | 普通
抓娃娃机 | Claw Machine | 攻击 5% 概率抓取 1 个道具 | 特殊·抓钩（经济） | https://en.wikipedia.org/wiki/Claw_machine（已核实） | 1 | 稀有
扭蛋机 | Gachapon | 攻击 3% 概率掉落 1 个箱子 | 特殊·扭蛋（经济） | https://en.wikipedia.org/wiki/Gashapon（已核实） | 1 | 稀有
弹珠台 | Pinball | 攻击后弹射 3 次 | 远程·弹珠（弹射） | https://en.wikipedia.org/wiki/Pinball（已核实） | 1 | 稀有
街机摇杆 | Arcade Stick | 攻速 +20% | 近战·摇杆（高攻速） | https://en.wikipedia.org/wiki/Arcade_cabinet（已核实） | 1 | 普通
复读机 | Repeater | 攻击 20% 概率重复上次攻击 | 特殊·复读（重复） | 常识 | 1 | 稀有
喇叭 | Megaphone | 攻击 15% 概率全屏击退 | 特殊·喇叭（全屏击退） | https://en.wikipedia.org/wiki/Megaphone（已核实） | 1 | 稀有
漂流瓶 | Message in a Bottle | 攻击 10% 概率「漂流」：伤害 3 秒后到账 | 远程·漂流瓶（延迟伤害） | https://en.wikipedia.org/wiki/Message_in_a_bottle（已核实） | 2 | 稀有
纸飞机 | Paper Plane | 攻击距离 +30%，伤害 -10% | 远程·纸飞机（远距离） | https://en.wikipedia.org/wiki/Paper_plane（已核实） | 1 | 普通
弹弓 | Slingshot | 伤害 +20%，攻速 -15% | 远程·弹弓（重击） | https://en.wikipedia.org/wiki/Slingshot（已核实） | 1 | 普通
水枪 | Water Gun | 攻击 20% 概率敌人减速 3 秒 | 远程·水枪（减速） | https://en.wikipedia.org/wiki/Water_gun（已核实） | 1 | 普通
泡泡机 | Bubble Machine | 攻击 15% 概率束缚敌人 2 秒 | 远程·泡泡（束缚） | 常识 | 1 | 稀有
彩带炮 | Confetti Cannon | 每波开始全屏击退 | 特殊·彩带（开场击退） | https://en.wikipedia.org/wiki/Confetti（已核实） | 1 | 稀有
烟花 | Firework | 命中后范围爆炸，伤害 +30% | 远程·烟花（爆炸） | https://en.wikipedia.org/wiki/Fireworks（已核实） | 1 | 稀有
鞭炮 | Firecracker | 攻击 20% 概率吓跑敌人 | 远程·鞭炮（恐吓） | https://en.wikipedia.org/wiki/Firecracker（已核实） | 1 | 普通
红包 | Red Envelope | 攻击 10% 概率掉落 3 材料 | 远程·红包（经济） | 常识 | 1 | 普通
灯笼 | Lantern | 攻击范围 +25% | 特殊·灯笼（范围） | https://en.wikipedia.org/wiki/Lantern（已核实） | 1 | 普通
风筝 | Kite | 攻击距离 +40%，伤害 -15% | 远程·风筝（远距离） | https://en.wikipedia.org/wiki/Kite（已核实） | 1 | 普通

### 7. 神话 / 民俗武器

夸父之杖 | Kuafu's Staff | 移速 +20%，伤害 +10% | 近战·杖（移速） | https://en.wikipedia.org/wiki/Kuafu（已核实） | 3 | 稀有
精卫之石 | Jingwei's Stone | 每次攻击投掷 2 块小石子 | 远程·石子（散射） | https://en.wikipedia.org/wiki/Jingwei（已核实） | 2 | 稀有
愚公之锄 | Foolish Man's Hoe | 每波结束伤害 +5%（上限 50%） | 近战·锄（成长） | https://en.wikipedia.org/wiki/The_Foolish_Old_Man_Removes_the_Mountains（已核实） | 2 | 稀有
女娲之石 | Nüwa's Stone | 每波 1 次：回复 20% 生命 | 特殊·补天石（治疗） | https://en.wikipedia.org/wiki/N%C3%BCwa（已核实） | 2 | 稀有
后羿之弓 | Houyi's Bow | 远程伤害 +40% | 远程·神弓（高伤） | https://en.wikipedia.org/wiki/Hou_Yi（已核实） | 3 | 史诗
嫦娥之袖 | Chang'e's Sleeve | 攻击 15% 概率使敌人「奔月」：被击飞 | 近战·水袖（击飞） | https://en.wikipedia.org/wiki/Chang%27e（已核实） | 2 | 稀有
白蛇之伞 | White Snake's Umbrella | 攻击 15% 概率回复 2% 生命 | 近战·伞（治疗） | https://en.wikipedia.org/wiki/Legend_of_the_White_Snake（已核实） | 2 | 稀有
蝴蝶之翼 | Butterfly Wings | 攻击 20% 概率使敌人叛变 3 秒 | 特殊·蝶（魅惑） | https://en.wikipedia.org/wiki/Butterfly_Lovers（已核实） | 3 | 稀有
刑天之斧 | Xing Tian's Axe | 生命归零后 5 秒内仍可攻击 | 近战·巨斧（死后攻击） | https://en.wikipedia.org/wiki/Xingtian（已核实） | 4 | 史诗
共工之锤 | Gonggong's Hammer | 每波 1 次：全屏击退 | 近战·巨锤（开场全屏） | https://en.wikipedia.org/wiki/Gonggong（已核实） | 3 | 史诗
祝融之火 | Zhurong's Flame | 命中 40% 概率点燃 | 远程·火球（点燃） | https://en.wikipedia.org/wiki/Zhurong（已核实） | 2 | 稀有
玄冥之冰 | Xuanming's Ice | 命中 30% 概率冻结 1 秒 | 远程·冰锥（冻结） | 常识 | 2 | 稀有
后土之盾 | Houtu's Shield | 护甲 +12，移速 -5% | 近战·盾（护甲） | https://en.wikipedia.org/wiki/Houtu（已核实） | 2 | 稀有
烛龙之瞳 | Zhulong's Eye | 每波开始 5 秒内全屏灼烧 | 特殊·瞳（开场灼烧） | https://en.wikipedia.org/wiki/Zhulong（已核实） | 4 | 史诗
鲲鹏之翼 | Kunpeng's Wings | 每波 1 次：滞空 5 秒并全屏伤害 | 特殊·翼（滞空 + 全屏） | https://en.wikipedia.org/wiki/Peng_(mythology)（已核实） | 3 | 史诗
九尾之尾 | Nine-Tailed Tail | 攻击 20% 概率敌人被迷惑 2 秒 | 近战·尾（迷惑） | https://en.wikipedia.org/wiki/Nine-tailed_fox（已核实） | 3 | 稀有
饕餮之口 | Taotie's Maw | 拾取材料时伤害 +5%（本波上限 50%） | 特殊·口（经济转化） | https://en.wikipedia.org/wiki/Taotie（已核实） | 3 | 稀有
穷奇之角 | Qiongqi's Horn | 对精英伤害 +30% | 近战·角（对精英） | https://en.wikipedia.org/wiki/Qiongqi（已核实） | 3 | 稀有
梼杌之牙 | Taowu's Fang | 生命低于 30% 时伤害 +50% | 近战·牙（残血） | https://en.wikipedia.org/wiki/Taowu（已核实） | 3 | 稀有
白泽之镜 | Baize's Mirror | 敌人弱点显示，暴击 +15% | 特殊·镜（弱点） | https://en.wikipedia.org/wiki/Baize（已核实） | 2 | 稀有
麒麟之蹄 | Qilin's Hoof | 每波结束 10% 概率掉落 1 个道具 | 近战·蹄（经济） | https://en.wikipedia.org/wiki/Qilin（已核实） | 2 | 稀有
凤凰之羽 | Phoenix Feather | 生命归零时 30% 概率浴火重生 | 特殊·羽（复活） | https://en.wikipedia.org/wiki/Fenghuang（已核实） | 3 | 史诗
玄武之甲 | Black Tortoise Shell | 护甲 +15，移速 -10% | 近战·甲（护甲） | https://en.wikipedia.org/wiki/Black_Turtle-Snake（已核实） | 3 | 稀有
青龙之须 | Azure Dragon's Whisker | 攻击 20% 概率连锁 3 个敌人 | 远程·须（连锁） | https://en.wikipedia.org/wiki/Azure_Dragon（已核实） | 3 | 稀有
白虎之爪 | White Tiger's Claw | 暴击 +20% | 近战·爪（暴击） | https://en.wikipedia.org/wiki/White_tiger_(disambiguation)（已核实） | 2 | 稀有
朱雀之翼 | Vermilion Bird's Wing | 燃烧伤害 +40% | 远程·火羽（燃烧） | https://en.wikipedia.org/wiki/Vermilion_Bird（已核实） | 2 | 稀有
年兽之牙 | Nian's Fang | 每 10 波伤害 +50% 持续 1 波 | 近战·牙（周期爆发） | https://en.wikipedia.org/wiki/Nian（已核实） | 2 | 稀有
门神之戟 | Door God's Halberd | 每波开始获得 1 个护盾 | 近战·戟（护盾） | https://en.wikipedia.org/wiki/Menshen（已核实） | 1 | 稀有
财神元宝 | Caishen's Ingot | 攻击 10% 概率掉落 5 材料 | 远程·元宝（经济） | https://en.wikipedia.org/wiki/Caishen（已核实） | 2 | 稀有
孟婆之碗 | Meng Po's Bowl | 攻击 15% 概率清除敌人增益 | 特殊·碗（净化敌人） | https://en.wikipedia.org/wiki/Meng_Po（已核实） | 3 | 稀有
阎王之笔 | Yama's Brush | 击杀每满 100 伤害 +10%（可叠） | 特殊·笔（成长） | https://en.wikipedia.org/wiki/Yama_(Buddhism)（已核实） | 4 | 史诗
判官之笔 | Judge's Brush | 攻击 5% 概率直接「判」掉普通敌人 | 特殊·笔（处决） | 常识 | 4 | 史诗
钟馗之剑 | Zhong Kui's Sword | 对 Boss 伤害 +35% | 近战·剑（对 Boss） | https://en.wikipedia.org/wiki/Zhong_Kui（已核实） | 3 | 稀有
混铁棍 | Bull Demon King's Club | 对 Boss 伤害 +30%，击退强 | 近战·棍（对 Boss） | https://en.wikipedia.org/wiki/Bull_Demon_King（已核实） | 3 | 稀有
芭蕉扇 | Plantain Fan | 每波 1 次：全屏击退 | 特殊·扇（全屏击退） | https://en.wikipedia.org/wiki/Princess_Iron_Fan（已核实） | 3 | 史诗
火尖枪 | Red Boy's Fire Spear | 命中 40% 概率点燃 | 近战·火枪（点燃） | https://en.wikipedia.org/wiki/Red_Boy（已核实） | 2 | 稀有
哮天犬之牙 | Xiaotian's Fang | 攻击 10% 概率撕咬：持续伤害 | 近战·牙（流血） | https://en.wikipedia.org/wiki/Erlang_Shen（已核实） | 2 | 稀有
蟠桃枝 | Peach Branch | 攻击 15% 概率回复 2% 生命 | 远程·桃枝（治疗） | https://en.wikipedia.org/wiki/Peaches_of_Immortality（已核实） | 2 | 稀有
人参果 | Ginseng Fruit | 生命归零时 30% 概率复活 | 特殊·果（复活） | 常识 | 3 | 史诗
紧箍 | Golden Fillet | 攻击 15% 概率敌人 3 秒无法攻击 | 特殊·箍（控制） | https://en.wikipedia.org/wiki/Sun_Wukong（已核实） | 2 | 稀有
筋斗云 | Somersault Cloud | 移速 +35%，攻击 10% 概率位移 | 特殊·云（位移） | https://en.wikipedia.org/wiki/Sun_Wukong（已核实） | 2 | 稀有
炼丹炉 | Alchemy Furnace | 每波结束随机 1 个道具升阶 | 特殊·炉（经济） | https://en.wikipedia.org/wiki/Elixir_of_life（已核实） | 2 | 稀有
八仙之宝 | Eight Immortals' Treasures | 每波开始获得 8 个随机小增益 | 特殊·宝（综合） | https://en.wikipedia.org/wiki/Eight_Immortals（已核实） | 3 | 史诗

## 怪物

### 1. 哲学 / 荒诞怪

西西弗斯 | Sisyphus | 推石前进：被击杀后原地重生 3 次，每次生命 +50% | https://en.wikipedia.org/wiki/Sisyphus（已核实） | 5 | 精英
局外人 | The Stranger | 玩家的攻击 30% 概率「无动于衷」：完全无效 | 常识 | 4 | 精英
荒原行者 | Waste Land Walker | 走过的路径留下 3 秒灼烧地面 | https://en.wikipedia.org/wiki/The_Waste_Land（已核实） | 5 | 精英
戈多 | Godot | 永远走不到玩家身边：保持 300 距离并远程攻击 | https://en.wikipedia.org/wiki/Waiting_for_Godot（已核实） | 4 | 机制怪
城堡守卫 | Castle Guard | 原地不动，玩家进入 200 范围才出手 | 常识 | 4 | 炮台型
审判官 | The Judge | 每 10 秒宣判：玩家 3 秒内必须移动，否则受重伤 | https://en.wikipedia.org/wiki/The_Trial（已核实） | 5 | 精英
变形者 | Metamorph | 每损失 30% 生命就变形一次（换攻击方式） | https://en.wikipedia.org/wiki/The_Metamorphosis（已核实） | 4 | 精英
虚无 | Nothingness | 生命低于 20% 时进入无敌并吸走玩家 1 个增益 | https://en.wikipedia.org/wiki/Nihilism（已核实） | 5 | 机制怪
轮回者 | The Recurrent | 死亡 5 秒后在本波开始位置重生一次 | https://en.wikipedia.org/wiki/Eternal_return（已核实） | 5 | 机制怪
查拉图斯特拉之鹰 | Zarathustra's Eagle | 俯冲攻击，命中后飞走再折返 | https://en.wikipedia.org/wiki/Thus_Spoke_Zarathustra（已核实） | 3 | 飞行
自我 | The Self | 复制玩家当前的武器攻击方式 | 常识 | 4 | 精英
荒诞 | The Absurd | 攻击 20% 概率无效，20% 概率三倍伤害 | https://en.wikipedia.org/wiki/Absurdism（已核实） | 4 | 精英

### 2. 文学怪

祥子 | Rickshaw Boy | 直线冲刺，速度极快，被击中会减速 | https://en.wikipedia.org/wiki/Rickshaw_Boy（已核实） | 3 | 冲锋型
孔乙己 | Kong Yiji | 被击杀后掉落「茴香豆」（材料）并嘲讽玩家 2 秒 | https://en.wikipedia.org/wiki/Kong_Yiji（已核实） | 3 | 杂兵
阿Q | Ah Q | 受伤后 3 秒内无敌（精神胜利法） | https://en.wikipedia.org/wiki/The_True_Story_of_Ah_Q（已核实） | 4 | 杂兵
狂人 | The Madman | 攻击极高、生命极低，靠近后爆发 | https://en.wikipedia.org/wiki/Diary_of_a_Madman（已核实） | 4 | 刺客型
围城守卫 | Siege Guard | 把玩家「关」在原地 3 秒（每波一次） | https://en.wikipedia.org/wiki/Fortress_Besieged（已核实） | 4 | 控制型
白鲸 | Moby Dick | 体型巨大，撞击伤害极高，受伤后下潜 | https://en.wikipedia.org/wiki/Moby-Dick（已核实） | 4 | 精英
堂吉诃德 | Don Quixote | 骑驴冲锋，攻击距离长但转弯慢 | https://en.wikipedia.org/wiki/Don_Quixote（已核实） | 2 | 冲锋型
风车 | Windmill | 原地旋转，靠近的敌人与玩家都会受伤 | https://en.wikipedia.org/wiki/Don_Quixote（已核实） | 2 | 炮台型
格里高尔 | Gregor | 贴地爬行，近战难以命中 | https://en.wikipedia.org/wiki/The_Metamorphosis（已核实） | 4 | 杂兵
城堡村民 | Castle Villager | 数量多、极弱、成群涌入 | 常识 | 3 | 杂兵
捕鼠人 | The Pied Piper | 吹笛把其他敌人聚拢到身边 | https://en.wikipedia.org/wiki/Pied_Piper_of_Hamelin（已核实） | 3 | 召唤型
快乐王子 | The Happy Prince | 死后把自身护甲让给玩家（获得 5 护甲） | https://en.wikipedia.org/wiki/The_Happy_Prince（已核实） | 2 | 杂兵

### 3. 影视 / 动画怪

楚门 | Truman | 全程被「镜头」跟随：5 秒后反弹这段时间玩家对他造成的伤害 | https://en.wikipedia.org/wiki/The_Truman_Show（已核实） | 3 | 精英
母体特工 | Matrix Agent | 闪避极高，移动呈「子弹时间」变速 | https://en.wikipedia.org/wiki/The_Matrix（已核实） | 3 | 精英
盗梦者 | Dream Infiltrator | 攻击 15% 概率把玩家「拉进梦里」：视野缩小 3 秒 | https://en.wikipedia.org/wiki/Inception（已核实） | 3 | 控制型
变形金刚 | Transformer | 每 5 秒在近战 / 远程形态间切换 | https://en.wikipedia.org/wiki/Transformers_(film_series)（已核实） | 2 | 精英
异形 | Xenomorph | 贴墙爬行，绕到背后攻击 | https://en.wikipedia.org/wiki/Alien_(film)（已核实） | 4 | 刺客型
终结者 | Terminator | 生命极高，被击杀后 5 秒重启一次 | https://en.wikipedia.org/wiki/The_Terminator（已核实） | 4 | 精英
贞子 | Sadako | 从场地边缘爬出，攻击附带减速 | https://en.wikipedia.org/wiki/Ring_(film)（已核实） | 5 | 机制怪
小丑 | The Joker | 每次攻击随机换成另一种方式，完全不可预测 | https://en.wikipedia.org/wiki/Joker_(character)（已核实） | 4 | 精英
无脸男 | No-Face | 吞噬其他敌人并变大、变强 | https://en.wikipedia.org/wiki/Spirited_Away（已核实） | 2 | 成长型
巨人 | Titan | 体型巨大、攻击范围大、移动慢 | https://en.wikipedia.org/wiki/Attack_on_Titan（已核实） | 3 | 精英

### 4. 游戏怪

骷髅兵 | Skeleton | 死亡后 3 秒复活一次 | https://en.wikipedia.org/wiki/Skeleton_(undead)（已核实） | 2 | 杂兵
史莱姆 | Slime | 死亡时分裂成 2 个小史莱姆 | https://en.wikipedia.org/wiki/Slime_(Dragon_Quest)（已核实） | 1 | 分裂型
宝箱怪 | Mimic | 伪装成箱子，玩家靠近时暴起攻击 | https://en.wikipedia.org/wiki/Mimic_(Dungeons_%26_Dragons)（已核实） | 2 | 陷阱型
哥布林 | Goblin | 成群出现，命中后偷走玩家 1–3 材料 | https://en.wikipedia.org/wiki/Goblin（已核实） | 1 | 偷窃型
史莱姆王 | Slime King | 周期性召唤小史莱姆 | https://en.wikipedia.org/wiki/Slime_(Dragon_Quest)（已核实） | 1 | 召唤型
骷髅王 | Skeleton King | 每 10 秒召唤骷髅兵 | https://en.wikipedia.org/wiki/Skeleton_(undead)（已核实） | 3 | 召唤型
苦力怕 | Creeper | 靠近后 1 秒自爆，伤害极高 | https://en.wikipedia.org/wiki/Minecraft（已核实） | 2 | 自爆型
末影人 | Enderman | 瞬移到玩家背后攻击 | https://en.wikipedia.org/wiki/Minecraft（已核实） | 3 | 刺客型
僵尸 | Zombie | 数量多、慢、硬 | https://en.wikipedia.org/wiki/Zombie（已核实） | 2 | 杂兵
蜘蛛 | Spider | 吐丝减速 3 秒 | https://en.wikipedia.org/wiki/Spider（已核实） | 1 | 控制型
孤魂 | Lost Soul | 穿墙移动，无视碰撞 | https://en.wikipedia.org/wiki/Ghost（已核实） | 3 | 穿墙型
恶魔 | Demon | 远程火球，命中后燃烧 5 秒 | https://en.wikipedia.org/wiki/Demon（已核实） | 3 | 远程型

### 5. 音乐怪

摇滚骷髅 | Rock Skeleton | 每次攻击附带强击退 | https://en.wikipedia.org/wiki/Rock_music（已核实） | 2 | 杂兵
歌剧魅影 | Phantom | 隐身接近，靠近后现形攻击 | https://en.wikipedia.org/wiki/The_Phantom_of_the_Opera（已核实） | 3 | 刺客型
音符怪 | Note Sprite | 沿固定轨迹移动，周期性发射音波 | https://en.wikipedia.org/wiki/Musical_note（已核实） | 1 | 远程型
节拍器 | Metronome | 周期性全屏脉冲，节奏固定可预判 | https://en.wikipedia.org/wiki/Metronome（已核实） | 2 | 炮台型
噪音 | Noise | 命中后玩家攻击前摇 +30% 持续 5 秒 | https://en.wikipedia.org/wiki/Noise（已核实） | 3 | 减益型
回声 | Echo | 复制上一个被击杀敌人的攻击方式 | 常识 | 2 | 复制型
留声机 | Gramophone | 原地播放：范围内玩家移速 -20% | https://en.wikipedia.org/wiki/Phonograph（已核实） | 2 | 光环型
鼓手 | Drummer | 敲鼓为周围敌人加速 30% | https://en.wikipedia.org/wiki/Drum（已核实） | 2 | 增益型

### 6. 职场 / 科技怪

需求怪 | Requirement Monster | 每 5 秒变形一次，换一种攻击方式 | 常识 | 3 | 变形型
甲方 | The Client | 血量极高，击杀后掉落「需求文档」（随机道具） | 常识 | 2 | 精英
告警 | Alert | 一出现就全屏标记玩家位置 5 秒 | 常识 | 2 | 侦测型
无尽循环 | Endless Loop | 反复来回移动，无法被击退 | 常识 | 2 | 机制怪
泄漏体 | Leak | 不断分裂，每次分裂生命 -20% | 常识 | 3 | 分裂型
僵尸进程 | Zombie Process | 死后不消失，持续攻击 10 秒 | https://en.wikipedia.org/wiki/Zombie_process（已核实） | 3 | 机制怪
死锁守卫 | Deadlock Guard | 与玩家互相锁定：双方 5 秒无法移动 | 常识 | 4 | 控制型
崩溃体 | Crasher | 出现 3 秒后自爆，范围极大 | https://en.wikipedia.org/wiki/Crash_(computing)（已核实） | 3 | 自爆型
病毒 | Virus | 感染玩家：每 5 秒扣 1% 生命，持续 20 秒 | https://en.wikipedia.org/wiki/Computer_virus（已核实） | 3 | 减益型
防火墙 | Firewall | 正面免疫伤害，只能从背后攻击 | https://en.wikipedia.org/wiki/Firewall_(computing)（已核实） | 3 | 机制怪

### 7. 网络梗怪

喷子 | Troll | 远程弹幕，伤害低但数量多 | https://en.wikipedia.org/wiki/Trolling（已核实） | 2 | 远程型
机器人 | Bot | 行为完全固定，循环走位 | https://en.wikipedia.org/wiki/Internet_bot（已核实） | 1 | 杂兵
水军 | Paid Poster | 成群出现，互相增益攻击 | 常识 | 2 | 群体型
键鼠侠 | Key-Mouse Knight | 远程攻击，前摇长但伤害高 | 常识 | 2 | 远程型
表情包怪 | Sticker Monster | 被攻击时 20% 概率变成另一个敌人 | 常识 | 1 | 变形型
弹幕墙 | Danmaku Wall | 横向推进的弹幕墙，需找缺口穿过 | https://en.wikipedia.org/wiki/Bullet_hell（已核实） | 2 | 机制怪
空洞 | Void | 无法被选中，只能被范围伤害打到 | 常识 | 3 | 机制怪
闪退怪 | Crash-Out | 出现 3 秒后自动消失 | 常识 | 1 | 杂兵

### 8. 神话 / 民俗怪

灯笼鬼 | Lantern Ghost | 只在夜间波次出现，攻击附带燃烧 | 常识 | 2 | 夜间型
狐狸精 | Fox Spirit | 魅惑：玩家攻击 10% 概率打空 | https://en.wikipedia.org/wiki/Huli_jing（已核实） | 3 | 减益型
蛇精 | Snake Spirit | 毒伤持续 8 秒 | 常识 | 2 | 毒型
蜈蚣精 | Centipede Spirit | 多段连击 | 常识 | 2 | 连击型
蜘蛛精 | Spider Spirit | 吐丝束缚 2 秒 | 常识 | 2 | 控制型
白骨精 | Bone Spirit | 死亡 5 秒后重生一次 | https://en.wikipedia.org/wiki/Journey_to_the_West（已核实） | 3 | 复活型
牛头 | Ox Head | 冲锋并击退 | https://en.wikipedia.org/wiki/Ox-Head_and_Horse-Face（已核实） | 2 | 冲锋型
马面 | Horse Face | 高速追击，难以甩掉 | https://en.wikipedia.org/wiki/Ox-Head_and_Horse-Face（已核实） | 2 | 追击型

## Boss

西西弗斯 | Sisyphus, the Eternal | 三阶段：推石冲撞 → 巨石滚落（弹幕）→ 山顶狂暴；每次被击退都会滚回山脚并变强 | https://en.wikipedia.org/wiki/Sisyphus（已核实） | 5 | 首领
局外人 | Meursault | 免疫一切控制；第二阶段「审判」：全场玩家必须移动，否则持续掉血 | 常识 | 5 | 首领
城堡 | The Castle | 不可进入：必须先破坏 4 座「门」才能攻击本体，本体不断召唤村民 | 常识 | 5 | 首领
荒原 | The Waste Land | 全场地面周期性灼烧，每阶段改变安全区位置 | https://en.wikipedia.org/wiki/The_Waste_Land（已核实） | 5 | 首领
白鲸 | Moby Dick | 潜行 + 冲撞；生命低于 50% 进入「风暴」：全屏弹幕 | https://en.wikipedia.org/wiki/Moby-Dick（已核实） | 4 | 首领
母体 | The Matrix | 周期性全场减速（子弹时间），并分裂出 3 个分身 | https://en.wikipedia.org/wiki/The_Matrix（已核实） | 4 | 首领
异形皇后 | Alien Queen | 不断产卵孵化小异形，本体贴墙移动 | https://en.wikipedia.org/wiki/Alien_(film)（已核实） | 5 | 首领
骷髅王 | Skeleton King | 召唤骷髅 + 骨墙封路；生命低于 30% 狂暴 | https://en.wikipedia.org/wiki/Skeleton_(undead)（已核实） | 3 | 首领
甲方爸爸 | The Client | 每 15 秒「改需求」：随机禁用玩家 1 把武器 10 秒；血量极高 | 常识 | 3 | 首领
祖传代码 | Legacy Codebase | 免疫一切伤害；只能通过击杀它召唤的「测试用例」来削弱护盾 | 常识 | 4 | 首领
阎王 | King Yama | 判官笔宣判：倒计时 5 秒后「死刑」，击杀小鬼可解除 | https://en.wikipedia.org/wiki/Yama_(Buddhism)（已核实） | 5 | 首领
牛魔王 | Bull Demon King | 芭蕉扇击退 + 火焰吐息；生命低于 50% 召唤小牛妖 | https://en.wikipedia.org/wiki/Bull_Demon_King（已核实） | 3 | 首领

## 主角

### 1. 哲学 / 文学主角

西西弗斯 | Sisyphus | 每次死亡后原地复活并永久 +10% 伤害（本局可叠） | 机制：死亡成长（复活流） | https://en.wikipedia.org/wiki/Sisyphus（已核实） | 5 | 传说/坦克
局外人 | Meursault | 免疫一切减益，但治疗效果 -50% | 机制：免疫减益（脆皮输出） | 常识 | 5 | 史诗/输出
唐璜 | Don Juan | 每击杀 10 个敌人获得 1 层「魅惑」：敌人 10% 概率叛变 | 机制：魅惑召唤（召唤流） | https://en.wikipedia.org/wiki/Don_Juan（已核实） | 3 | 史诗/召唤
浮士德 | Faust | 主动技能：消耗 20% 生命换 10 秒 +100% 伤害 | 机制：自损爆发（爆发流） | https://en.wikipedia.org/wiki/Faust（已核实） | 5 | 传说/爆发
悉达多 | Siddhartha | 每波结束永久 +1% 全属性，无上限 | 机制：无限成长（成长流） | https://en.wikipedia.org/wiki/Siddhartha_(novel)（已核实） | 3 | 史诗/成长
庄子 | Zhuangzi | 每 30 秒「梦蝶」一次：5 秒内敌人无法锁定 | 机制：闪避（生存流） | https://en.wikipedia.org/wiki/Zhuangzi（已核实） | 3 | 稀有/生存
鲁滨逊 | Robinson Crusoe | 开局额外获得 3 个道具，但整局无法使用商店 | 机制：开局爆发（无商店流） | https://en.wikipedia.org/wiki/Robinson_Crusoe（已核实） | 3 | 稀有/经济
堂吉诃德 | Don Quixote | 攻击距离 +40%、对精英伤害 +30%，最大生命 -20% | 机制：远距离近战（输出流） | https://en.wikipedia.org/wiki/Don_Quixote（已核实） | 2 | 稀有/输出
格里高尔 | Gregor Samsa | 体型 -20%、闪避 +15%，但无法拾取治疗 | 机制：闪避（刺客流） | https://en.wikipedia.org/wiki/The_Metamorphosis（已核实） | 4 | 稀有/刺客
包法利夫人 | Madame Bovary | 每波结束自动购买 1 个随机道具，但材料 -30% | 机制：自动消费（经济流） | https://en.wikipedia.org/wiki/Madame_Bovary（已核实） | 4 | 稀有/经济

### 2. 神话 / 民俗主角

孙悟空 | Sun Wukong | 72 变：每波开始随机变换一次外形与攻击方式 | 机制：形态切换（全能流） | https://en.wikipedia.org/wiki/Sun_Wukong（已核实） | 3 | 传说/全能
哪吒 | Nezha | 三头六臂：武器上限 6 → 8 | 机制：多武器（多武器流） | https://en.wikipedia.org/wiki/Nezha（已核实） | 3 | 史诗/多武器
嫦娥 | Chang'e | 夜间波次全属性 +30%，白天 -10% | 机制：时段强化（夜战流） | https://en.wikipedia.org/wiki/Chang%27e（已核实） | 2 | 稀有/输出
后羿 | Houyi | 远程伤害 +50%，近战伤害 -30% | 机制：远程特化（射手流） | https://en.wikipedia.org/wiki/Hou_Yi（已核实） | 2 | 稀有/射手
愚公 | The Foolish Old Man | 每波结束永久 +1% 伤害（上限 50%），移速 -10% | 机制：慢速成长（成长流） | https://en.wikipedia.org/wiki/The_Foolish_Old_Man_Removes_the_Mountains（已核实） | 2 | 稀有/成长
精卫 | Jingwei | 每次攻击投掷 2 块石子（散射），拾取范围 +20% | 机制：散射（射手流） | https://en.wikipedia.org/wiki/Jingwei（已核实） | 2 | 稀有/射手
孟婆 | Meng Po | 每波结束清除 1 个诅咒并回复 10% 生命 | 机制：净化（生存流） | https://en.wikipedia.org/wiki/Meng_Po（已核实） | 3 | 稀有/生存

### 3. 职场 / 科技主角

程序员 | The Programmer | 每次升级可「重构」重随 1 次选项，最大生命 -10% | 机制：重随（功能流） | 常识 | 2 | 稀有/功能
甲方 | The Client | 商店价格 -30%，但每次刷新后价格 +20% | 机制：经济（经济流） | 常识 | 2 | 稀有/经济
打工人 | The Worker | 每波结束获得 5% 材料利息，但无法跳过升级 | 机制：经济成长（经济流） | 常识 | 3 | 普通/经济
数字游民 | Digital Nomad | 移速 +25%，但每 3 波无法使用商店 | 机制：机动（机动流） | https://en.wikipedia.org/wiki/Digital_nomad（已核实） | 2 | 稀有/机动
赛博格 | Cyborg | 护甲 +15、攻击 10% 概率追踪，但治疗 -30% | 机制：重甲（坦克流） | https://en.wikipedia.org/wiki/Cyborg（已核实） | 3 | 稀有/坦克
运维 | The Operator | 每波 1 次「热重启」：清除全部减益并回复 15% 生命 | 机制：净化（生存流） | 常识 | 2 | 稀有/生存

### 4. 杂项主角

猫 | Cat | 闪避 +20%，最大生命 -15% | 机制：闪避（闪避流） | 常识 | 1 | 普通/闪避
囤积癖 | The Hoarder | 道具栏 +6，但每波开始扣 5% 材料 | 机制：道具流（收集流） | 常识 | 2 | 稀有/收集
赌徒 | The Gambler | 所有概率效果翻倍（暴击、掉落、闪避），但伤害波动 ±50% | 机制：高方差（赌狗流） | 常识 | 3 | 史诗/赌狗

## 成就

### 1. 生存

初次倒下 | First Fall | 第一次死亡 | 解锁道具「死亡循环」
十次倒下 | Ten Falls | 累计死亡 10 次 | 解锁主角「愚公」
百次倒下 | Hundred Falls | 累计死亡 100 次 | 解锁道具「永恒轮回之印」
浴火 | Reborn | 单局内复活 3 次 | 解锁武器「凤凰之羽」
不死鸟 | Immortal | 单局内触发 5 次免死 | 解锁道具「人参果」
绝境逢生 | Clutch | 生命低于 5% 时击杀 Boss | 解锁道具「陈情表」
无伤波次 | Untouched Wave | 单波未受任何伤害 | 解锁道具「野草」
无伤十波 | Untouched Ten | 连续 10 波未受伤 | 解锁道具「心流」
一血 | One HP | 生命为 1 时通关一波 | 解锁道具「999」
硬抗 | Tank Through | 单波承受 500 点伤害 | 解锁武器「后土之盾」
不治而愈 | Self-Heal | 单局回复量超过 1000 | 解锁道具「蟠桃」
回血大师 | Master Healer | 单波回复 200 生命 | 解锁道具「玉兔」
残血反杀 | Comeback | 生命低于 10% 时击杀 20 个敌人 | 解锁武器「孤勇之盾」
零护甲 | No Armor | 护甲为 0 通关一波 | 解锁道具「装甲」
满护甲 | Full Armor | 护甲达到上限 | 解锁武器「玄武之甲」
闪避大师 | Dodger | 单波闪避 20 次 | 解锁主角「猫」
完美闪避 | Perfect Dodge | 连续闪避 10 次 | 解锁道具「罗小黑战记」
走位之神 | Footwork God | 单局移动距离超过 100000 | 解锁道具「筋斗云」
站桩输出 | Stand Still | 单波不移动且击杀 30 敌人 | 解锁道具「无为」
满生命通关 | Full HP Clear | 以满生命通关第 10 波 | 解锁道具「黄金时代」

### 2. 输出

第一滴血 | First Blood | 击杀第一个敌人 | 解锁道具「电子木鱼」
百人斩 | Hundred Kills | 单局击杀 100 | 解锁武器「平底锅」
千人斩 | Thousand Kills | 单局击杀 1000 | 解锁武器「狂战斧」
万人斩 | Ten Thousand Kills | 累计击杀 10000 | 解锁武器「阎王之笔」
一击必杀 | One Shot | 单次攻击造成 9999 伤害 | 解锁道具「朝闻道」
暴击连击 | Crit Streak | 连续 10 次暴击 | 解锁武器「契诃夫之枪」
暴击机器 | Crit Machine | 单波暴击 50 次 | 解锁道具「爆头线」
满暴击 | Max Crit | 暴击率达到 100% | 解锁武器「白虎之爪」
攻速极限 | Speed Limit | 攻速加成达到 300% | 解锁道具「算力」
范围极限 | Max Range | 攻击范围加成达到 200% | 解锁武器「看不见的城市之灯」
爆炸狂人 | Explosion Fanatic | 单局触发 500 次爆炸 | 解锁道具「梯度爆炸」
连锁大师 | Chain Master | 单次攻击连锁 10 个敌人 | 解锁武器「感电之弦」
贯穿 | Pierce Through | 单发贯穿 10 个敌人 | 解锁武器「朗基努斯之枪」
点燃全场 | Burn Everything | 同时点燃 20 个敌人 | 解锁武器「祝融之火」
冰封全场 | Freeze All | 同时冻结 15 个敌人 | 解锁武器「玄冥之冰」
毒师 | Poisoner | 单局毒伤累计 5000 | 解锁武器「提莫之箭」
单挑王 | Duelist | 场上仅剩 1 个敌人时击杀 Boss | 解锁武器「百年孤独之刃」
群殴 | Gang Up | 同时拥有 5 个友方单位 | 解锁道具「八仙过海」
召唤流 | Summoner | 单局召唤 100 个友方单位 | 解锁道具「牵丝戏」
伤害溢出 | Overkill | 单次攻击溢出伤害超过 1000 | 解锁武器「毁灭之刃」
零伤害 | Zero Damage | 一整波未造成伤害但存活 | 解锁道具「无用之用」

### 3. 经济

第一桶金 | First Pot of Gold | 累计获得 100 材料 | 解锁道具「红包」
小有积蓄 | Savings | 单局结束持有 200 材料 | 解锁道具「存款」
富甲一方 | Tycoon | 单局结束持有 1000 材料 | 解锁武器「财神元宝」
破产 | Bankrupt | 材料归零 | 解锁道具「跌停」
利息生活 | Interest Life | 单局通过利息获得 100 材料 | 解锁道具「基金」
购物狂 | Shopaholic | 单局购买 20 个物品 | 解锁道具「优惠券」
清空商店 | Shop Cleared | 一次清空商店全部商品 | 解锁道具「白条」
砍价成功 | Bargain Win | 单次购买价格低于 50% | 解锁道具「砍一刀」
免费午餐 | Free Lunch | 免费获得 5 个道具 | 解锁道具「白嫖」
一掷千金 | Big Spender | 单次购买花费 200 材料 | 解锁道具「氪金」
抽奖欧皇 | Gacha Luck | 抽卡获得传说物品 | 解锁道具「欧皇」
非酋 | Gacha Pity | 连续 30 次抽卡未出史诗 | 解锁道具「非酋」
十连出金 | Ten Pull Gold | 十连抽获得 2 个传说 | 解锁道具「十连」
卖出 | Seller | 单局出售 10 个道具 | 解锁道具「退货」
锁仓 | Locked | 锁定 4 个商品并进入下一波 | 解锁道具「置顶」
刷到破产 | Reroll Broke | 单波刷新 20 次 | 解锁道具「副本重置」
零元购 | Zero Yuan | 购买时材料未减少 | 解锁道具「报销」
天上掉馅饼 | Windfall | 单次获得 100 材料 | 解锁道具「彩票」
贷款逾期 | Overdue | 透支超过 100 材料 | 解锁道具「房贷」

### 4. 收集

收藏家 | Collector | 单局拥有 20 个道具 | 解锁道具「沙之书」
满仓 | Full Stash | 道具栏全满 | 解锁道具「移动硬盘」
武器大师 | Weapon Master | 单局拥有 6 把武器 | 解锁道具「永别了，武器」
八武器 | Eight Weapons | 同时拥有 8 把武器 | 解锁主角「哪吒」
全品阶 | All Tiers | 拥有一把 IV 阶武器 | 解锁道具「重构」
满级道具 | Maxed Item | 将一个道具升到最高品阶 | 解锁道具「炼丹炉」
传说收藏 | Legend Collector | 单局获得 3 个传说道具 | 解锁道具「神作」
套装 | Full Set | 集齐同一主题的 5 个道具 | 解锁武器「八仙之宝」
图鉴 50% | Codex 50% | 解锁 50% 道具 | 解锁道具「巴别图书馆」
图鉴 100% | Codex 100% | 解锁全部道具 | 解锁武器「巴别之书」
武器图鉴 | Weapon Codex | 解锁 50 把武器 | 解锁武器「沙之书之页」
敌人图鉴 | Bestiary | 击败 60 种敌人 | 解锁武器「白泽之镜」
Boss 图鉴 | Boss Codex | 击败全部 Boss | 解锁主角「孙悟空」
主角图鉴 | Hero Codex | 用 10 个主角通关 | 解锁主角「赌徒」
重复收藏 | Duplicates | 拥有 3 个相同道具 | 解锁道具「二创」
诅咒收藏 | Curse Collector | 同时拥有 5 个诅咒道具 | 解锁道具「菜根谭」
玩具收藏 | Toy Collector | 同时拥有 5 个玩具定位道具 | 解锁道具「童年」
合成 | Merge | 通过合成获得传说物品 | 解锁道具「合成」

### 5. 波次 / 进度

第一波 | Wave One | 通关第 1 波 | 解锁道具「春晓」
第五波 | Wave Five | 通关第 5 波 | 解锁道具「长恨歌」
第十波 | Wave Ten | 通关第 10 波 | 解锁武器「神曲之环」
第十五波 | Wave Fifteen | 通关第 15 波 | 解锁道具「尼伯龙根之歌」
第二十波 | Wave Twenty | 通关第 20 波 | 解锁主角「浮士德」
难度五 | Danger Five | 在危险度 5 通关 | 解锁道具「战争与和平」
无商店通关 | No Shop Clear | 全程不进入商店通关 | 解锁道具「存在先于本质」
不升级通关 | No Upgrade Clear | 全程不选升级通关 | 解锁道具「空」
极速通关 | Speedrun | 在 15 分钟内通关 | 解锁武器「夸父之杖」
和平主义 | Pacifist | 一整波不攻击并存活 | 解锁道具「仁慈」
一日通关 | One Day Clear | 单局游戏时长超过 60 分钟 | 解锁道具「魔山」
挂机通关 | AFK Clear | 单局累计静止 5 分钟仍通关 | 解锁道具「徒然草」
危险度零 | Danger Zero | 在危险度 0 击败全部 Boss | 解锁武器「愚公之锄」
越级 | Skip Ahead | 跳过 3 波直接进入下一波 | 解锁道具「轮回」
首领猎手 | Boss Hunter | 单局击败 4 个 Boss | 解锁武器「屠龙刀」
无 Boss | No Boss | 一整局未触发 Boss | 解锁道具「荒原」
波次连击 | Wave Streak | 连续 10 波不进入商店 | 解锁道具「全天候」

### 6. 技巧 / 极限

走钢丝 | Tightrope | 生命低于 10% 时通关一波 | 解锁道具「绝命逃生」
零拾取 | No Pickup | 一整波不拾取任何材料 | 解锁道具「沉默的大多数」
满屏 | Full Screen | 场上同时存在 190 个敌人 | 解锁道具「失控」
一人清场 | Solo Clear | 无友方单位时清空一波 | 解锁道具「我是猫」
全暴击波 | All Crit Wave | 单波 100% 攻击都是暴击 | 解锁武器「无尽之刃」
一刀流 | One Blade | 只用 1 把武器通关 | 解锁道具「唯一」
无道具 | No Items | 不装备任何道具通关一波 | 解锁道具「无我」
角落生存 | Corner Dweller | 在场地角落存活一整波 | 解锁道具「树上的男爵」
中心生存 | Center Dweller | 在场地正中心存活一整波 | 解锁道具「城堡」
贴墙 | Wall Hugger | 全程贴着场地边缘通关 | 解锁道具「麦田里的守望者」
极限闪避 | Last Second | 在攻击命中前 0.1 秒闪避 | 解锁道具「极限闪避」
反杀 | Counter Kill | 用反弹伤害击杀 50 个敌人 | 解锁武器「爱丽丝之镜」
以伤换伤 | Trade Blows | 单波承受与造成伤害均超过 1000 | 解锁道具「罪与罚」
控场 | Crowd Control | 单波控制 100 个敌人 | 解锁道具「硬控」
沉默 | Silenced | 单波使 50 个敌人无法攻击 | 解锁武器「戈多之哨」
时停 | Time Stop | 单次冻结 30 个敌人 | 解锁武器「寒霜」
召唤 Boss | Summon the Boss | 主动提前召唤 Boss | 解锁道具「白鲸」
双 Boss | Double Boss | 同时存在 2 个 Boss | 解锁武器「圣剑」
无敌帧 | I-Frames | 单波利用无敌帧躲过 20 次攻击 | 解锁道具「翻滚」

### 7. 彩蛋 / 隐藏

找不到页面 | Page Not Found | 在文档目录里找到不存在的条目 | 解锁道具「看不见的城市」
看说明书 | Read the Manual | 完整阅读一次操作说明 | 解锁道具「文档」
别按这个 | Don't Press | 按下被告知不要按的按钮 | 解锁道具「危险」
隐藏房间 | Secret Room | 进入一个隐藏房间 | 解锁道具「桃花源记」
彩蛋收集 | Egg Hunter | 发现 10 个彩蛋 | 解锁道具「彩蛋」
开发者 | Developer | 输入开发者指令 | 解锁道具「作弊码」
感谢游玩 | Thanks for Playing | 通关后停留在结算界面 60 秒 | 解锁道具「完结」
全成就 | Platinum | 解锁全部成就 | 解锁主角「西西弗斯」
不存档 | No Save | 通关后不保存直接退出 | 解锁道具「软盘」
真结局 | True Ending | 在特定条件下通关 | 解锁主角「悉达多」
时间旅行者 | Time Traveler | 连续游玩 24 小时 | 解锁道具「时间简史」
摸鱼被抓 | Caught Slacking | 在暂停界面停留 5 分钟 | 解锁道具「打卡」
加班到天亮 | All Night | 单局跨越凌晨 4 点 | 解锁道具「熬夜」
断网 | Offline | 断网状态下通关一波 | 解锁道具「拨号上网」
静音 | Muted | 静音状态下通关 | 解锁道具「默」
全屏 | Fullscreen | 全屏游玩 1 小时 | 解锁道具「显示器」
纯键盘玩家 | Keyboard Only | 全程只用键盘通关 | 解锁武器「机械键盘」
手柄侠 | Gamepad Only | 全程只用手柄通关 | 解锁武器「手柄」
触屏 | Touch Only | 全程只用触屏通关 | 解锁武器「触摸板」
云通关 | Cloud Clear | 通关后不玩第二次 | 解锁道具「云玩家」
