// SPDX-License-Identifier: MIT
//! French, English, Japanese and Simplified Chinese strings, and the numbers as each language writes them.

use zerotorrent_core::State;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Fr,
    En,
    Ja,
    Zh,
}

pub const LANGS: [Lang; 4] = [Lang::Fr, Lang::En, Lang::Ja, Lang::Zh];

impl Lang {
    /// From a locale such as `fr_FR.UTF-8` or `zh_CN`; anything unknown gives French.
    pub fn from_code(code: &str) -> Lang {
        let c = code.to_lowercase();
        if c.starts_with("en") {
            Lang::En
        } else if c.starts_with("ja") {
            Lang::Ja
        } else if c.starts_with("zh") {
            Lang::Zh
        } else {
            Lang::Fr
        }
    }

    pub fn code(self) -> &'static str {
        ["fr", "en", "ja", "zh"][self as usize]
    }

    pub fn next(self) -> Lang {
        LANGS[(self as usize + 1) % LANGS.len()]
    }

    /// Face of the Noto Sans CJK collection (Han glyphs differ: Japanese = 0, Simplified Chinese = 2).
    pub fn cjk_face(self) -> u32 {
        if self == Lang::Zh {
            2
        } else {
            0
        }
    }
}

macro_rules! strings {
    ($($name:ident: $fr:expr, $en:expr, $ja:expr, $zh:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Str { $($name),* }

        pub const ALL: &[Str] = &[$(Str::$name),*];

        pub fn tr(lang: Lang, s: Str) -> &'static str {
            match s { $(Str::$name => [$fr, $en, $ja, $zh][lang as usize]),* }
        }
    };
}

strings! {
    KeyAdd: "ajout", "add", "追加", "添加";
    KeyPause: "pause", "pause", "一時停止", "暂停";
    KeyDelete: "suppr.", "delete", "削除", "删除";
    KeyHelp: "aide", "help", "ヘルプ", "帮助";
    KeyQuit: "quitter", "quit", "終了", "退出";
    KeyOk: "valider", "OK", "決定", "确定";
    KeyCancel: "annuler", "cancel", "取消", "取消";
    KeyBack: "retour", "back", "戻る", "返回";
    KeyLang: "langue", "language", "言語", "语言";
    Free: "libre", "free", "空き", "可用";
    Empty: "Aucun torrent.", "No torrents.", "トレントはありません。", "没有种子。";
    EmptyAdd: "a : taper un lien magnet", "a: type a magnet link", "a：マグネットリンクを入力", "a：输入磁力链接";
    EmptyWatch: "ou déposer un .torrent dans :", "or drop a .torrent file in:", "または .torrent をここに置く：", "或将 .torrent 文件放入：";
    AddTitle: "Ajouter un magnet", "Add a magnet link", "マグネットリンクを追加", "添加磁力链接";
    AddHint: "Tapez le lien (magnet:?xt=…)", "Type the link (magnet:?xt=…)", "リンクを入力 (magnet:?xt=…)", "输入链接 (magnet:?xt=…)";
    DeleteTitle: "Supprimer ?", "Delete?", "削除しますか？", "删除？";
    DeleteKeep: "Retirer de la liste", "Remove from the list", "リストから外す", "从列表移除";
    DeleteFiles: "Retirer et effacer les fichiers", "Remove and erase the files", "外してファイルも消す", "移除并删除文件";
    HelpMove: "choisir un torrent", "pick a torrent", "トレントを選ぶ", "选择种子";
    HelpPause: "pause ou reprise", "pause or resume", "一時停止／再開", "暂停或继续";
    HelpWatch: "Les .torrent déposés ici sont ajoutés :", "The .torrent files dropped here are added:", "ここに置いた .torrent は自動で追加：", "放入此处的 .torrent 会自动添加：";
    HelpFiles: "Fichiers reçus :", "Downloaded files:", "保存先：", "下载位置：";
    HelpScreen: "L'écran peut s'éteindre : les transferts continuent.", "The screen may turn off: transfers go on.", "画面が消えても転送は続きます。", "屏幕关闭后传输仍会继续。";
    HelpTagline: "Le BitTorrent de poche, léger et têtu", "A pocket BitTorrent client, light and stubborn", "ポケットの BitTorrent、軽くて粘り強い", "口袋里的 BitTorrent，轻巧又执着";
    HelpKeysTitle: "Les touches", "The keys", "キー操作", "按键";
    HelpMagnet: "lien magnet", "magnet link", "マグネット", "磁力链接";
    HelpRemove: "retirer", "remove", "外す", "移除";
    HelpSwarmTitle: "Déposez, l'essaim fait le reste", "Drop it, the swarm does the rest", "置くだけ、あとは群れにおまかせ", "放进去，其余交给群体";
    HelpScreenTitle: "Écran éteint, ça continue", "Screen off, still going", "画面オフでも続く", "熄屏也不停";
    HelpCreditsTitle: "Merci", "Thanks", "謝辞", "致谢";
    HelpHint: "Esc retour    ←→ scène    m son", "Esc back    ←→ scene    m sound", "Esc 戻る    ←→ 場面    m 音", "Esc 返回    ←→ 场景    m 声音";
    HelpScroller: "ZEROTORRENT POUR CARDPUTERZERO ... tapez un magnet, déposez un .torrent, éteignez l'écran : l'essaim travaille pour vous ... salut à toute la famille ZeroStack ...", "ZEROTORRENT FOR THE CARDPUTERZERO ... type a magnet, drop a .torrent, turn the screen off: the swarm works for you ... greetings to the whole ZeroStack family ...", "CARDPUTERZERO のための ZEROTORRENT ... マグネットを入力、.torrent を置いて、画面を消しても群れが働きます ... ZeroStack ファミリーにご挨拶 ...", "为 CARDPUTERZERO 打造的 ZEROTORRENT ... 输入磁力链接，放入 .torrent，关掉屏幕：群体替你干活 ... 向 ZeroStack 全家问好 ...";
    SetLocalSend: "Recevoir par LocalSend", "Receive with LocalSend", "LocalSend で受信", "通过 LocalSend 接收";
    SetWeb: "Page web (téléphone)", "Web page (phone)", "ウェブページ（スマホ）", "网页（手机）";
    LocalSendOn: "Visible sous le nom « ZeroTorrent » dans LocalSend", "Shown as \"ZeroTorrent\" in LocalSend", "LocalSend に「ZeroTorrent」として表示", "在 LocalSend 中显示为“ZeroTorrent”";
    WebCode: "code", "code", "コード", "代码";
    IncomingTitle: "Réception LocalSend", "LocalSend transfer", "LocalSend 受信", "LocalSend 接收";
    IncomingFrom: "veut vous envoyer :", "wants to send you:", "から送信：", "想发送给你：";
    KeyAccept: "accepter", "accept", "受け取る", "接收";
    KeyRefuse: "refuser", "refuse", "断る", "拒绝";
    Received: "Reçu par LocalSend :", "Received with LocalSend:", "LocalSend で受信：", "已通过 LocalSend 接收：";
    RefusedNotTorrent: "Refusé (seuls les .torrent) :", "Refused (.torrent files only):", "拒否（.torrent のみ）：", "已拒绝（仅限 .torrent）：";
    NoName: "(lecture des métadonnées)", "(reading the metadata)", "（メタデータ取得中）", "（正在获取元数据）";
    KeySettings: "réglages", "settings", "設定", "设置";
    KeyChoose: "choisir", "choose", "選択", "选择";
    KeyChange: "changer", "change", "変更", "更改";
    KeyEdit: "modifier", "edit", "編集", "编辑";
    KeyDetail: "détail", "detail", "詳細", "详情";
    SettingsTitle: "Réglages", "Settings", "設定", "设置";
    SetLang: "Langue", "Language", "言語", "语言";
    SetDown: "Limite de réception", "Download limit", "受信の上限", "下载限速";
    SetUp: "Limite d'envoi", "Upload limit", "送信の上限", "上传限速";
    SetPeers: "Pairs par torrent", "Peers per torrent", "トレントごとのピア", "每个种子的节点数";
    SetPort: "Port d'écoute", "Listening port", "待ち受けポート", "监听端口";
    SetUpnp: "Ouvrir le port (UPnP)", "Open the port (UPnP)", "ポート開放 (UPnP)", "自动开放端口 (UPnP)";
    SetDir: "Dossier", "Folder", "保存先", "下载位置";
    Unlimited: "aucune", "none", "なし", "无";
    Auto: "auto", "auto", "自動", "自动";
    Yes: "oui", "yes", "はい", "是";
    No: "non", "no", "いいえ", "否";
    NextStart: "* au prochain démarrage de ZeroTorrent", "* at the next start of ZeroTorrent", "* 次回の起動時に反映", "* 下次启动时生效";
    Restart: "Pris en compte au prochain démarrage.", "Applied at the next start.", "次回の起動時に反映されます。", "下次启动时生效。";
    DetailState: "État", "State", "状態", "状态";
    DetailSize: "Taille", "Size", "サイズ", "大小";
    DetailGot: "reçu", "received", "受信", "已下载";
    DetailSent: "Envoyé", "Sent", "送信", "已上传";
    DetailRatio: "ratio", "ratio", "比率", "分享率";
    DetailSpeed: "Vitesse", "Speed", "速度", "速度";
    DetailLeft: "Reste", "Left", "残り", "剩余";
    DetailFolder: "Dossier", "Folder", "保存先", "位置";
    Added: "Ajouté :", "Added:", "追加しました：", "已添加：";
    AlreadyThere: "Déjà dans la liste :", "Already in the list:", "すでにリストにあります：", "已在列表中：";
    Failed: "Erreur :", "Error:", "エラー：", "错误：";
    Adding: "Lien envoyé, lecture des métadonnées…", "Link sent, reading the metadata…", "送信しました。メタデータ取得中…", "已发送，正在获取元数据…";
}

/// The name of a language in that language.
pub fn lang_name(lang: Lang) -> &'static str {
    ["Français", "English", "日本語", "中文"][lang as usize]
}

/// A speed limit in kB/s, 0 meaning none.
pub fn limit(lang: Lang, kbps: u32) -> String {
    if kbps == 0 {
        tr(lang, Str::Unlimited).to_owned()
    } else {
        speed(lang, kbps as u64 * 1000)
    }
}

/// The state as one short word.
pub fn state(lang: Lang, s: State) -> &'static str {
    let words = match s {
        State::Metadata => ["métadonnées", "metadata", "メタデータ", "元数据"],
        State::Checking => ["vérification", "checking", "検証中", "校验中"],
        State::Downloading => ["réception", "downloading", "受信中", "下载中"],
        State::Seeding => ["partage", "seeding", "シード中", "做种中"],
        State::Paused => ["en pause", "paused", "一時停止", "已暂停"],
        State::Error => ["erreur", "error", "エラー", "错误"],
    };
    words[lang as usize]
}

/// Number of peers.
pub fn peers(lang: Lang, n: u32) -> String {
    match lang {
        Lang::Fr => format!("{n} pair{}", if n > 1 { "s" } else { "" }),
        Lang::En => format!("{n} peer{}", if n == 1 { "" } else { "s" }),
        Lang::Ja => format!("ピア {n}"),
        Lang::Zh => format!("{n} 个节点"),
    }
}

/// A size in bytes with three significant digits at most: `1,8 Mo` in French, `1.8 MB` in English.
pub fn size(lang: Lang, bytes: u64) -> String {
    let units: [&str; 5] = match lang {
        Lang::Fr => ["o", "ko", "Mo", "Go", "To"],
        _ => ["B", "kB", "MB", "GB", "TB"],
    };
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1000.0 && u < units.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    let text = if u == 0 || v >= 10.0 { format!("{v:.0}") } else { format!("{v:.1}") };
    let text = if lang == Lang::Fr { text.replace('.', ",") } else { text };
    format!("{text} {}", units[u])
}

/// A speed: `1,8 Mo/s`.
pub fn speed(lang: Lang, bytes_per_second: u64) -> String {
    format!("{}/s", size(lang, bytes_per_second))
}

/// Time left, rounded to what matters: `45 s`, `12 min`, `2 h 05`, `3 j`.
pub fn eta(lang: Lang, seconds: u64) -> String {
    let (min, hour, day) = match lang {
        Lang::Fr => ("min", "h", "j"),
        Lang::En => ("min", "h", "d"),
        Lang::Ja => ("分", "時間", "日"),
        Lang::Zh => ("分", "小时", "天"),
    };
    let cjk = matches!(lang, Lang::Ja | Lang::Zh);
    let sep = if cjk { "" } else { " " };
    if seconds < 60 {
        let s = if cjk { "秒" } else { "s" };
        format!("{seconds}{sep}{s}")
    } else if seconds < 3600 {
        format!("{}{sep}{min}", seconds.div_ceil(60))
    } else if seconds < 86_400 {
        let (h, m) = (seconds / 3600, (seconds % 3600) / 60);
        if cjk {
            format!("{h}{hour}{m}{min}")
        } else {
            format!("{h} {hour} {m:02}")
        }
    } else {
        format!("{}{sep}{day}", seconds.div_ceil(86_400))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_string_exists_in_every_language() {
        for &s in ALL {
            for lang in LANGS {
                assert!(!tr(lang, s).trim().is_empty(), "{s:?} {lang:?}");
            }
        }
    }

    #[test]
    fn locales() {
        assert_eq!(Lang::from_code("en_US.UTF-8"), Lang::En);
        assert_eq!(Lang::from_code("zh_CN"), Lang::Zh);
        assert_eq!(Lang::from_code(""), Lang::Fr);
        assert_eq!(Lang::Zh.next(), Lang::Fr);
    }

    #[test]
    fn sizes_and_speeds() {
        assert_eq!(size(Lang::Fr, 0), "0 o");
        assert_eq!(size(Lang::Fr, 999), "999 o");
        assert_eq!(size(Lang::Fr, 1_840_000), "1,8 Mo");
        assert_eq!(size(Lang::En, 1_840_000), "1.8 MB");
        assert_eq!(size(Lang::En, 21_400_000_000), "21 GB");
        assert_eq!(size(Lang::En, 885_000_000), "885 MB");
        assert_eq!(speed(Lang::Fr, 96_000), "96 ko/s");
    }

    #[test]
    fn times_left() {
        assert_eq!(eta(Lang::Fr, 45), "45 s");
        assert_eq!(eta(Lang::Fr, 150), "3 min");
        assert_eq!(eta(Lang::En, 7500), "2 h 05");
        assert_eq!(eta(Lang::Ja, 7500), "2時間5分");
        assert_eq!(eta(Lang::Fr, 200_000), "3 j");
    }

    #[test]
    fn peers_plural() {
        assert_eq!(peers(Lang::Fr, 1), "1 pair");
        assert_eq!(peers(Lang::Fr, 23), "23 pairs");
        assert_eq!(peers(Lang::En, 0), "0 peers");
    }
}
