//! Embedded legal documents and user-facing notices shown inside the app.
//!
//! The Markdown files at the repository root are the single source of truth;
//! they are embedded at compile time so the in-app legal viewer works offline
//! and always matches the packaged copy.

use tuneunseal_core::APP_VERSION;

/// Prominent disclaimer required in the UI, README and legal documents.
pub const DISCLAIMER: &str = "TuneUnseal 与各音乐平台无任何关联、未获授权或认可。";

/// Short version label shown in legal modals and settings.
pub fn legal_version_label() -> String {
    format!("适用版本 v{APP_VERSION}")
}

/// Legal documents listed in Settings and the first-run notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegalDoc {
    Privacy,
    Terms,
    Copyright,
    Takedown,
    Security,
}

impl LegalDoc {
    pub const ALL: [LegalDoc; 5] = [
        LegalDoc::Privacy,
        LegalDoc::Terms,
        LegalDoc::Copyright,
        LegalDoc::Takedown,
        LegalDoc::Security,
    ];

    pub fn title(self) -> &'static str {
        match self {
            LegalDoc::Privacy => "隐私政策",
            LegalDoc::Terms => "用户协议",
            LegalDoc::Copyright => "版权声明",
            LegalDoc::Takedown => "侵权投诉与举报",
            LegalDoc::Security => "安全说明",
        }
    }

    pub fn file_name(self) -> &'static str {
        match self {
            LegalDoc::Privacy => "PRIVACY.md",
            LegalDoc::Terms => "TERMS.md",
            LegalDoc::Copyright => "COPYRIGHT.md",
            LegalDoc::Takedown => "TAKEDOWN.md",
            LegalDoc::Security => "SECURITY.md",
        }
    }

    pub fn content(self) -> &'static str {
        match self {
            LegalDoc::Privacy => include_str!("../../../PRIVACY.md"),
            LegalDoc::Terms => include_str!("../../../TERMS.md"),
            LegalDoc::Copyright => include_str!("../../../COPYRIGHT.md"),
            LegalDoc::Takedown => include_str!("../../../TAKEDOWN.md"),
            LegalDoc::Security => include_str!("../../../SECURITY.md"),
        }
    }
}

/// Template copied by the in-app report/complaint entry.
pub const COMPLAINT_TEMPLATE: &str = "【TuneUnseal 侵权/违法信息投诉】\n\
投诉人：\n\
联系方式：\n\
权利类型（著作权/商标权/其他）：\n\
权利证明材料：\n\
涉嫌侵权内容/位置（仓库路径、发布包名称与版本、插件标识与版本、具体页面）：\n\
事实与理由：\n\
真实性声明（本人保证以上内容真实、准确，并愿承担相应法律责任）：\n\
签名/日期：\n";
