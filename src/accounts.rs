//! What the settings window shows and changes: the accounts, which of them is used, and how the user is heard. Everything else is in the
//! settings file. Keys are kept apart from it, see `key::Safe`, and so is what is known about the user, see `memory`.
use crate::config::{Api, AuthMode, Config, DEEPSEEK, FAST, GPT_LIVE, Lang, OPENAI, Provider, STANDARD, Speed, with_line};
use crate::key::{Key, Safe};
use crate::memory::{self, Memory};
use crate::prompts::{Home, read_text, write_text};
use crate::ui::t;
use crate::{chatgpt, keys};
use anyhow::{Context, Result, anyhow};
use reqwest::StatusCode;
use serde_json::{Value, json};
use std::time::Duration;

/// The accounts, as the page of the window calls them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Who {
    DeepSeek,
    /// A ChatGPT plan.
    Plan,
    /// A key for OpenAI's API.
    Api,
}

impl Who {
    pub fn named(s: &str) -> Option<Self> {
        Some(match s {
            "deepseek" => Self::DeepSeek,
            "plan" => Self::Plan,
            "api" => Self::Api,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::DeepSeek => "deepseek",
            Self::Plan => "plan",
            Self::Api => "api",
        }
    }

    fn api(self) -> Api {
        if self == Self::DeepSeek { Api::DeepSeek } else { Api::OpenAi }
    }
}

/// Which accounts there are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Has {
    deepseek: bool,
    plan: bool,
    api: bool,
}

impl Has {
    fn of(cfg: &Config) -> Self {
        let key = |api: &str| cfg.named(api).is_ok_and(|p| cfg.key(&p.key_env).is_ok());
        Self { deepseek: key(DEEPSEEK), plan: chatgpt::signed_in(), api: key(OPENAI) }
    }

    fn has(&self, who: Who) -> bool {
        match who {
            Who::DeepSeek => self.deepseek,
            Who::Plan => self.plan,
            Who::Api => self.api,
        }
    }
}

/// The account this provider needs. One the user has named needs its own key.
fn needs(p: &Provider) -> Who {
    match (p.api, p.auth) {
        (Api::DeepSeek, _) => Who::DeepSeek,
        (Api::OpenAi, AuthMode::Chatgpt) => Who::Plan,
        (Api::OpenAi, AuthMode::ApiKey) => Who::Api,
    }
}

/// Who hears the user when they work on a ChatGPT plan, which does not pay for speech: whoever the settings name, if there is a key for them,
/// otherwise whoever there is a key for.
fn voice(p: &Provider, has: Has) -> Option<Who> {
    if !p.live.is_empty() && has.api {
        return Some(Who::Api);
    }
    let wanted = if p.transcribe.trim().eq_ignore_ascii_case(DEEPSEEK) { Who::DeepSeek } else { Who::Api };
    [wanted, Who::DeepSeek].into_iter().find(|w| has.has(*w))
}

fn fit_to(p: &mut Provider, has: Has) {
    if needs(p) != Who::Plan {
        return;
    }
    let v = voice(p, has);
    if v != Some(Who::Api) {
        p.live.clear();
    }
    if v == Some(Who::DeepSeek) {
        p.transcribe = DEEPSEEK.into();
    }
}

/// Without a key for speech the plan still works, with whatever there is instead.
pub fn fit(cfg: &mut Config) {
    let has = Has::of(cfg);
    fit_to(&mut cfg.provider, has);
}

/// What can be used if this account is gone, the most similar one first.
fn instead(gone: Who, has: Has) -> Option<Who> {
    let order = match gone {
        Who::Plan => [Who::Api, Who::DeepSeek],
        Who::Api => [Who::Plan, Who::DeepSeek],
        Who::DeepSeek => [Who::Plan, Who::Api],
    };
    order.into_iter().find(|w| has.has(*w))
}

/// Lines of the settings file: section, key and value as it is written there.
type Lines = Vec<(String, &'static str, String)>;

fn text(s: &str) -> String {
    Value::from(s).to_string()
}

fn use_it(who: Who) -> Lines {
    let mut l = vec![("model".into(), "provider", text(who.api().name()))];
    if who != Who::DeepSeek {
        l.push(("provider.openai".into(), "auth", text(if who == Who::Plan { "chatgpt" } else { "api_key" })));
    }
    l
}

/// Who writes down what is said, whichever model decides and acts. Only OpenAI has something that listens all the time without a model of
/// DeepSeek beside it, so with the others the microphone goes back to the push of a key.
fn hear_with(who: Who) -> Lines {
    let mut l = vec![("voice".into(), "provider", text(who.api().name()))];
    if who != Who::Api {
        l.push(("provider.openai".into(), "live", text("")));
    }
    l
}

/// Whether the microphone is always open, for every provider there is: whoever changes the model goes on talking as before.
fn talk(always: bool, cfg: &Config) -> Lines {
    let own = Some(cfg.provider.name.as_str()).filter(|n| Api::named(n).is_none());
    let one = |name: &str| {
        let p = cfg.named(name).ok()?;
        let live = match p.api {
            _ if !always => "",
            // whatever the user has written there themselves
            Api::OpenAi if !p.live.is_empty() => &p.live,
            Api::OpenAi => GPT_LIVE,
            Api::DeepSeek => DEEPSEEK,
        };
        Some((format!("provider.{name}"), "live", text(live)))
    };
    [OPENAI, DEEPSEEK].into_iter().chain(own).filter_map(one).collect()
}

/// What was pressed, as lines of the settings. None: there is no such thing.
fn chosen(id: &str, value: &str, cfg: &Config) -> Option<Lines> {
    let line = |section: &str, key: &'static str, value: &str| vec![(section.to_string(), key, text(value))];
    Some(match (id, value) {
        ("use", "gpt") => line("model", "provider", OPENAI),
        ("use", "deepseek") => line("model", "provider", DEEPSEEK),
        ("voice", "auto") => line("voice", "provider", ""),
        ("voice", _) => hear_with(Who::named(value).filter(|w| *w != Who::Plan)?),
        // only OpenAI has two speeds
        ("speed", "fast" | "normal") => line(&format!("provider.{}", gpt(cfg)), "tier", if value == "fast" { FAST } else { STANDARD }),
        ("pointer", "fast" | "slow") => line("mouse", "speed", value),
        ("lang", "zh" | "en") => line("app", "language", value),
        ("mic", _) => line("audio", "microphone", value),
        ("mode", "key" | "open") => talk(value == "open", cfg),
        ("key", _) if keys::to_hold(value).is_some() => line("hotkeys", "talk", value),
        _ => return None,
    })
}

/// The provider that is meant by "GPT": one the user has named counts while it is in use.
fn gpt(cfg: &Config) -> &str {
    if cfg.provider.api == Api::OpenAi { &cfg.provider.name } else { OPENAI }
}

pub struct Accounts(pub Home);

impl Accounts {
    /// The settings as they are. If they cannot be read, the window still opens: it is where they can be reset.
    fn config(&self) -> Config {
        Config::load(&self.0.settings(), None, None).unwrap_or_else(|_| Config::delivered()).beside(&self.0.0)
    }

    /// The account in use is there.
    pub fn ready(&self) -> bool {
        let cfg = self.config();
        let own = Api::named(&cfg.provider.name).is_none();
        if own && cfg.provider.auth == AuthMode::ApiKey { cfg.key(&cfg.provider.key_env).is_ok() } else { Has::of(&cfg).has(needs(&cfg.provider)) }
    }

    pub fn apply_proxy(&self) {
        if let Ok(cfg) = Config::load(&self.0.settings(), None, None) {
            crate::proxy::set(cfg.proxy);
        }
    }

    pub fn lang(&self) -> Lang {
        self.config().lang()
    }

    /// As it stands in the settings.
    pub fn microphone(&self) -> String {
        self.config().audio.microphone
    }

    /// Whose model is at work.
    pub fn api(&self) -> Api {
        self.config().provider.api
    }

    /// Everything the page shows. `mics`: the microphones there are.
    pub fn state(&self, mics: &[String]) -> Value {
        let cfg = self.config();
        let has = Has::of(&cfg);
        let openai = cfg.named(OPENAI).unwrap_or_default();
        let account = needs(&openai);
        let gives = |id: &str, name: &str, value: &str, options: [[&str; 2]; 2]| json!({"id": id, "name": name, "value": value, "options": options});
        // what comes of it with the accounts there are
        let mut now = cfg.provider.clone();
        fit_to(&mut now, has);
        let mic = &cfg.audio.microphone;
        // the settings may name only a part of it
        let mic = mics.iter().find(|m| !mic.is_empty() && m.to_lowercase().contains(&mic.to_lowercase())).unwrap_or(mic);
        let mut rows = vec![gives("use", "model", if cfg.provider.api == Api::DeepSeek { "deepseek" } else { "gpt" }, [["gpt", "GPT"], ["deepseek", "DeepSeek"]])];
        if cfg.provider.api == Api::OpenAi {
            rows.push(gives("speed", "speed", if [FAST, "priority"].contains(&cfg.provider.tier.as_str()) { "fast" } else { "normal" }, [["normal", "normal"], ["fast", "quick"]]));
        }
        rows.push(gives("pointer", "pointer", if cfg.mouse.speed == Speed::Slow { "slow" } else { "fast" }, [["slow", "slow"], ["fast", "fast"]]));
        // who writes down speech: a service of its own, or else whoever the model names
        let voice_provider = if cfg.voice.provider.trim().is_empty() { now.transcribe.trim().to_string() } else { cfg.voice.provider.trim().to_string() };
        let voice_api = Api::named(&voice_provider).or_else(|| {
            cfg.transcribe.iter().find(|(n, _)| n.trim().eq_ignore_ascii_case(&voice_provider)).and_then(|(_, l)| Api::named(l.api.trim()))
        });
        let voice_ready = match Api::named(&voice_provider) {
            Some(Api::DeepSeek) => has.deepseek,
            Some(Api::OpenAi) => has.api,
            None => cfg.transcriber().is_ok_and(|t| cfg.key(&t.key_env).is_ok()),
        };
        let voice_who = if voice_ready {
            match voice_api {
                Some(Api::DeepSeek) => Some(Who::DeepSeek),
                Some(Api::OpenAi) => Some(Who::Api),
                None => None,
            }
        } else {
            None
        };
        let voice_label = match Api::named(&voice_provider) {
            Some(Api::DeepSeek) => "DeepSeek".to_string(),
            Some(Api::OpenAi) => "OpenAI API".to_string(),
            None => voice_provider.clone(),
        };
        let voice_note = if voice_ready { voice_label } else { format!("{voice_label} · {}", t("未连接", "Not connected")) };
        json!({
            "use": if cfg.provider.api == Api::DeepSeek { "deepseek" } else { "gpt" },
            "gpt": account.name(),
            "registered": chatgpt::registered(),
            "voice": voice_who.map_or("", Who::name),
            "voice_auto": cfg.voice.provider.trim().is_empty(),
            "voice_provider": voice_provider,
            "voice_ready": voice_ready,
            "voice_note": voice_note,
            "acc": {"deepseek": has.deepseek, "plan": has.plan, "api": has.api},
            "lang": cfg.lang().name(),
            "rows": rows,
            "talk": {
                "mode": if now.live.is_empty() { "key" } else { "open" },
                // a ChatGPT plan does not pay for something that listens all the time
                "needs": if needs(&cfg.provider) == Who::Plan && !has.api { "api" } else { "" },
                "key": cfg.hotkeys.talk, "name": keys::pretty(&cfg.hotkeys.talk),
                "mic": mic, "mics": mics,
            },
            "prefs": {"lines": memory::lines(&self.preferences()).collect::<Vec<_>>(), "most": memory::MOST, "log": Self::memory().is_ok_and(|m| m.any())},
        })
    }

    /// What is known about the user. How long records are kept makes no difference here.
    fn memory() -> Result<Memory> {
        Memory::usual(0).context(NO_HOME)
    }

    /// The user's own preferences, one in each line.
    pub fn preferences(&self) -> String {
        Self::memory().map(|m| m.preferences()).unwrap_or_default()
    }

    /// Whoever is at work reads them again before the next step. Empty: there are none any more.
    pub fn set_preferences(&self, text: &str) -> Result<()> {
        Self::memory()?.set_preferences(text)
    }

    /// Delete what was done on the days before and today; whoever is at work forgets it, too.
    pub fn clear_history(&self) -> Result<()> {
        Self::memory()?.clear()
    }

    fn write(&self, lines: Lines) -> Result<()> {
        let path = self.0.settings();
        let mut all = read_text(&path)?;
        for (section, key, value) in lines {
            all = with_line(&all, &section, key, &value).map_err(anyhow::Error::msg)?;
        }
        write_text(&path, &all)
    }

    pub fn set(&self, id: &str, value: &str) -> Result<()> {
        if id == "gpt" && let Some(who) = Who::named(value).filter(|w| *w != Who::DeepSeek) {
            return self.write(self.switch(who));
        }
        self.write(chosen(id, value, &self.config()).with_context(|| format!("{id} = {value}"))?)
    }

    /// Use this account. What was only right for the plan does not stay behind.
    fn switch(&self, who: Who) -> Lines {
        let mut l = use_it(who);
        if who == Who::Api && self.config().named(OPENAI).is_ok_and(|p| needs(&p) == Who::Plan) {
            l.extend(hear_with(who));
        }
        l
    }

    /// Everything as it was delivered, but whoever is connected stays, and so do who is used and the language.
    pub fn reset(&self) -> Result<()> {
        let cfg = self.config();
        self.0.restore()?;
        let mut l = use_it(needs(&cfg.provider));
        l.push(("app".into(), "language", text(cfg.app.language.name())));
        self.write(l)
    }

    /// Try the key, keep it, and use it. `to`: "voice", only to hear the user, "open", the same, and all the time. The error is for the page.
    pub async fn connect(&self, who: Who, key: &str, to: &str) -> Result<(), String> {
        let p = self.config().named(who.api().name())?;
        let sane = Key::from(&p.key_env, key).map_err(|_| t(BAD_KEY.0, BAD_KEY.1))?;
        try_key(&p, &sane).await?;
        let keep = || -> Result<()> {
            Safe::usual().context(NO_HOME)?.put(&p.key_env, key)?;
            self.write(match to {
                "voice" => hear_with(who),
                "open" => [hear_with(who), talk(true, &self.config())].concat(),
                _ => self.switch(who),
            })
        };
        keep().map_err(|e| format!("{e:#}"))
    }

    /// The user has signed in with ChatGPT.
    pub fn signed_in(&self) -> Result<()> {
        self.write(use_it(Who::Plan))
    }

    pub async fn cut(&self, who: Who) -> Result<()> {
        let cfg = self.config();
        if who == Who::Plan {
            chatgpt::logout().await?;
        } else {
            let p = cfg.named(who.api().name()).map_err(|e| anyhow!(e))?;
            Safe::usual().context(NO_HOME)?.cut(&p.key_env, &cfg.env_file)?;
        }
        if needs(&cfg.provider) == who && let Some(other) = instead(who, Has::of(&cfg)) {
            self.write(self.switch(other))?;
        }
        Ok(())
    }

    /// What is left on the DeepSeek account; None: not known.
    pub async fn balance(&self) -> Option<String> {
        let cfg = self.config();
        let p = cfg.named(DEEPSEEK).ok()?;
        let r = client().ok()?.get(p.at("user/balance")).header("authorization", cfg.key(&p.key_env).ok()?.bearer()).send().await.ok()?;
        left(&serde_json::from_str(&r.text().await.ok()?).ok()?)
    }
}

const NO_HOME: &str = "USERPROFILE?";
const BAD_KEY: (&str, &str) = ("API Key 无效", "Invalid API key");
const NO_LINE: (&str, &str) = ("无法连接", "Can’t connect");

fn client() -> Result<reqwest::Client> {
    Ok(crate::proxy::client().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(15)).build()?)
}

/// Asks for the list of models, which costs nothing.
async fn try_key(p: &Provider, key: &Key) -> Result<(), String> {
    let r = async { client()?.get(p.at("models")).header("authorization", key.bearer()).send().await.map_err(anyhow::Error::from) }.await;
    let r = r.map_err(|_| t(NO_LINE.0, NO_LINE.1))?;
    let status = r.status();
    judged(status, &r.text().await.unwrap_or_default())
}

fn judged(status: StatusCode, answer: &str) -> Result<(), String> {
    match status {
        s if s.is_success() => Ok(()),
        StatusCode::UNAUTHORIZED => Err(t(BAD_KEY.0, BAD_KEY.1).into()),
        StatusCode::FORBIDDEN if answer.contains("country") => Err(t("当前地区不可用", "Not available in your region").into()),
        // a key that may do some things and not others, such as asking for this list
        StatusCode::FORBIDDEN => Ok(()),
        _ => Err(t(NO_LINE.0, NO_LINE.1).into()),
    }
}

fn left(v: &Value) -> Option<String> {
    let all = v["balance_infos"].as_array()?;
    let one = |b: &Value| Some(format!("{}{}", if b["currency"] == "CNY" { "¥" } else { "$" }, b["total_balance"].as_str()?));
    let all: Vec<String> = all.iter().filter_map(one).collect();
    (!all.is_empty()).then(|| all.join("  "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Language;

    fn after(lines: Lines) -> Config {
        let folder = std::env::temp_dir().join(format!("sayhand-accounts-{}", std::process::id()));
        let a = Accounts(Home(folder.clone()));
        a.0.prepare().unwrap();
        a.write(lines).unwrap();
        let cfg = Config::load(&a.0.settings(), None, None).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        cfg
    }

    #[test]
    fn what_is_pressed_ends_up_in_the_settings() {
        let new = Config::delivered();
        let press = |all: &[(&str, &str)]| after(all.iter().flat_map(|(id, value)| chosen(id, value, &new).unwrap()).collect());
        let c = press(&[("use", "deepseek"), ("pointer", "slow"), ("lang", "en"), ("mic", "麦克风 (USB \"A\")"), ("key", "ctrl+alt")]);
        assert_eq!((c.provider.api, c.mouse.speed, c.app.language, c.lang()), (Api::DeepSeek, Speed::Slow, Language::En, Lang::En));
        assert_eq!((c.audio.microphone.as_str(), c.hotkeys.talk.as_str()), ("麦克风 (USB \"A\")", "ctrl+alt"));
        assert_eq!([press(&[]), press(&[("speed", "normal")]), press(&[("speed", "fast")])].map(|c| c.provider.tier), [FAST, STANDARD, FAST]);
        assert_eq!(needs(&after(use_it(Who::Plan)).provider), Who::Plan);
        let c = press(&[("voice", "deepseek")]);
        assert_eq!((c.provider.live.as_str(), c.voice.provider.as_str()), ("", "deepseek"));
        assert_eq!(c.transcriber().unwrap().api, Api::DeepSeek);
        assert!(press(&[("voice", "auto")]).voice.provider.is_empty());
        // how the user talks is the same with every model
        for who in [OPENAI, DEEPSEEK] {
            let live = |c: Config| c.named(who).unwrap().live;
            assert!(live(press(&[])).is_empty() && !live(press(&[("mode", "open")])).is_empty(), "{who}");
            assert!(live(after([chosen("mode", "open", &new).unwrap(), chosen("mode", "key", &new).unwrap()].concat())).is_empty());
        }
        let c = press(&[("mode", "open"), ("voice", "api")]);
        assert_eq!((c.provider.live.as_str(), c.voice.provider.as_str()), (GPT_LIVE, OPENAI));
        assert_eq!(c.transcriber().unwrap().api, Api::OpenAi);
        for (id, value) in [("voice", "plan"), ("speed", "\"\nkey = 1"), ("log.dir", "x"), ("lang", "fr"), ("key", "a"), ("key", "ctrl"), ("mode", "")] {
            assert!(chosen(id, value, &new).is_none(), "{id} {value}");
        }
    }

    #[test]
    fn the_page_gets_everything_it_shows() {
        let folder = std::env::temp_dir().join(format!("sayhand-page-{}", std::process::id()));
        let a = Accounts(Home(folder.clone()));
        a.0.prepare().unwrap();
        let mics = ["麦克风阵列 (Realtek)", "耳机"].map(String::from);
        let rows = |s: &Value| s["rows"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let s = a.state(&mics);
        assert_eq!((rows(&s), &s["talk"]["mode"], &s["talk"]["name"]), (vec!["use".into(), "speed".into(), "pointer".into()], &json!("key"), &json!("F8")));
        assert_eq!((&s["voice_auto"], &s["voice_provider"]), (&json!(true), &json!("openai")));
        assert!(s["voice_note"].as_str().unwrap().starts_with("OpenAI API"));
        a.set("mic", "realtek").unwrap();
        a.set("use", "deepseek").unwrap();
        a.set("mode", "open").unwrap();
        let s = a.state(&mics);
        assert_eq!((rows(&s).len(), &s["talk"]["mode"], &s["talk"]["mic"], &s["use"]), (2, &json!("open"), &json!(mics[0]), &json!("deepseek")), "DeepSeek has one speed");
        // as it was delivered, but for who is used and the language
        a.set("lang", "en").unwrap();
        a.set("pointer", "slow").unwrap();
        a.reset().unwrap();
        let s = a.state(&mics);
        assert_eq!((&s["use"], &s["lang"], &s["talk"]["mode"], &s["talk"]["mic"], &s["rows"][1]["value"]), (&json!("deepseek"), &json!("en"), &json!("key"), &json!(""), &json!("fast")));
        assert_eq!((&s["voice_auto"], &s["voice_provider"]), (&json!(true), &json!("deepseek")));
        // a voice of its own, apart from the model that acts
        a.set("voice", "openai").unwrap();
        let s = a.state(&mics);
        assert_eq!((&s["voice_auto"], &s["voice_provider"]), (&json!(false), &json!("openai")));
        assert!(s["voice_note"].as_str().unwrap().starts_with("OpenAI API"));
        a.set("voice", "auto").unwrap();
        assert_eq!(a.state(&mics)["voice_provider"], &json!("deepseek"));
        assert!(a.set("nothing", "x").is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_plan_is_heard_by_whoever_there_is() {
        let plan = || Provider { auth: AuthMode::Chatgpt, live: GPT_LIVE.into(), ..Default::default() };
        for (has, live, by) in [
            (Has { plan: true, api: true, deepseek: true }, true, OPENAI),
            (Has { plan: true, api: false, deepseek: true }, false, DEEPSEEK),
            (Has { plan: true, ..Default::default() }, false, OPENAI),
        ] {
            let mut p = plan();
            fit_to(&mut p, has);
            assert_eq!((!p.live.is_empty(), p.transcribe.as_str()), (live, by), "{has:?}");
        }
        // whoever has chosen DeepSeek keeps it, and with a key of one's own nothing is changed
        let mut p = Provider { live: String::new(), transcribe: DEEPSEEK.into(), ..plan() };
        assert_eq!(voice(&p, Has { plan: true, api: true, deepseek: true }), Some(Who::DeepSeek));
        p.auth = AuthMode::ApiKey;
        p.live = "x".into();
        fit_to(&mut p, Has::default());
        assert_eq!(p.live, "x");
    }

    #[test]
    fn another_account_takes_over() {
        let all = Has { deepseek: true, plan: true, api: true };
        assert_eq!(instead(Who::Plan, Has { plan: false, ..all }), Some(Who::Api));
        assert_eq!(instead(Who::DeepSeek, Has { deepseek: true, ..Default::default() }), None);
        assert_eq!(instead(Who::Api, Has { deepseek: true, ..Default::default() }), Some(Who::DeepSeek));
    }

    #[test]
    fn answers_are_understood() {
        assert!(judged(StatusCode::OK, "").is_ok() && judged(StatusCode::FORBIDDEN, "missing scopes").is_ok());
        assert_eq!(judged(StatusCode::UNAUTHORIZED, "").unwrap_err(), "API Key 无效");
        assert_eq!(judged(StatusCode::FORBIDDEN, "unsupported_country_region_territory").unwrap_err(), "当前地区不可用");
        assert_eq!(judged(StatusCode::BAD_GATEWAY, "").unwrap_err(), "无法连接");
        let v = json!({"is_available": true, "balance_infos": [{"currency": "CNY", "total_balance": "23.60"}]});
        assert_eq!(left(&v).as_deref(), Some("¥23.60"));
        assert_eq!(left(&json!({"error": 1})), None);
    }
}
