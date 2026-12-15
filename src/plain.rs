//! Plain-language explanations and the red/green/yellow verdict.
//!
//! Rule ids are engineer shorthand (SEC005 / HIGH / -12). This module turns
//! them into sentences a non-developer can act on, and derives the one-line
//! "can I install this?" verdict shown at the top of every report.

use crate::models::{Category, Finding, Severity};

/// One-sentence, everyday-language explanation for a rule id.
pub fn explain(rule_id: &str, category: Category) -> &'static str {
    match rule_id {
        "SEC001" => "这里写死了密钥或访问令牌——别人拿到这个文件就能直接用你的账号",
        "SEC002" => "仓库里提交了 .env 环境变量文件，里面的密码、密钥会跟着代码一起泄露",
        "SEC003" => {
            "出现了危险的系统命令（删文件、放开全部权限、反向连接等），运行它可能破坏你的电脑"
        }
        "SEC004" => "直接从网上下载程序来运行却没锁定版本——下载源被人动手脚就会中招",
        "SEC005" => {
            "文档里藏着试图操纵 AI 的指令（比如“忽略之前的规则”），可能让 AI 做你没让它做的事"
        }
        "SEC006" => "文件里夹着看不见的特殊字符，常被用来把恶意内容藏在肉眼看不见的地方",
        "SEC007" => {
            "名字里混用了长相相似的不同文字（比如西里尔字母冒充拉丁字母），是仿冒骗人的常见手法"
        }
        "SGR001" => "缺少 SKILL.md 说明文件，工具不知道这个技能是干什么的",
        "SGR002" => "SKILL.md 开头的说明信息（YAML 头部）格式不对，解析不了",
        "SGR003" => "SKILL.md 头部缺少必要字段（名字或描述）",
        "SGR004" => "描述写得太短或太敷衍，AI 看了不知道什么时候该用这个技能",
        "SGR005" => "技能名字和文件夹名对不上，管理多个技能时容易搞混",
        "SGR006" => "SKILL.md 正文几乎是空的，没有可执行的使用说明",
        "CON001" => "说明里声明要用的工具和实际用的对不上，可能越权调用了没声明的工具",
        "CON002" => "声称只做只读操作，实际却在改文件或执行命令，言行不一",
        "CON003" => "这个技能一会儿干这一会儿干那，范围太杂，效果和安全性都难以保证",
        _ => match category {
            Category::Security => "这个条目可能带来安全风险，建议对照修复建议看一眼",
            Category::Structure => "这是技能包结构或规范上的问题，一般不影响安全",
            Category::Consistency => "这是说明与实际行为不一致的问题，建议核对一下",
        },
    }
}

/// Traffic-light verdict for one finding list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerdictLevel {
    /// No findings worth worrying about.
    Green,
    /// Suspicious, but nothing outright dangerous.
    Yellow,
    /// Secrets / injection / dangerous commands: do not install.
    Red,
}

impl VerdictLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            VerdictLevel::Green => "green",
            VerdictLevel::Yellow => "yellow",
            VerdictLevel::Red => "red",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            VerdictLevel::Green => "\u{1f7e2}",
            VerdictLevel::Yellow => "\u{1f7e1}",
            VerdictLevel::Red => "\u{1f534}",
        }
    }
}

/// The one-line conclusion a normal user reads first.
#[derive(Debug, Clone)]
pub struct Verdict {
    pub level: VerdictLevel,
    /// Headline sentence (already includes the emoji).
    pub headline: String,
    /// 1-based index (in severity order) of the finding to look at first.
    pub watch_index: Option<usize>,
}

impl Verdict {
    /// Judge a finding list. `ordered` is the same list as displayed in the
    /// report (severity order), used to compute the "look at item N" pointer.
    pub fn from_findings(findings: &[Finding]) -> Verdict {
        let sec_bad = findings.iter().any(|f| {
            f.category == Category::Security
                && matches!(f.severity, Severity::Critical | Severity::High)
                && !f.baselined
        });
        let visible = findings.iter().filter(|f| !f.baselined).count();

        if sec_bad {
            Verdict {
                level: VerdictLevel::Red,
                headline: format!(
                    "{} 发现密钥/注入语句/危险命令，不建议安装",
                    VerdictLevel::Red.emoji()
                ),
                watch_index: first_watch(findings),
            }
        } else if visible > 0 {
            Verdict {
                level: VerdictLevel::Yellow,
                headline: format!(
                    "{} 有 {} 个可疑点，已用白话标注原因，建议看一眼第 {} 条",
                    VerdictLevel::Yellow.emoji(),
                    visible,
                    first_watch(findings).unwrap_or(1),
                ),
                watch_index: first_watch(findings),
            }
        } else {
            Verdict {
                level: VerdictLevel::Green,
                headline: format!("{} 没发现明显问题，可以安装", VerdictLevel::Green.emoji()),
                watch_index: None,
            }
        }
    }
}

/// Index (1-based, severity order) of the first finding worth a human look.
fn first_watch(findings: &[Finding]) -> Option<usize> {
    let mut best: Option<(usize, u8)> = None;
    for (i, f) in findings.iter().enumerate() {
        if f.baselined {
            continue;
        }
        let rank = f.severity.rank();
        if best.map(|(_, r)| rank > r).unwrap_or(true) {
            best = Some((i, rank));
        }
    }
    best.map(|(i, _)| i + 1)
}
