//! «MyKeynote › Настройки… › Слайд‑шоу», как у Keynote: настройки показа одни на всю
//! программу и хранятся в её папке настроек, поэтому инструмент `preferences`
//! работает только с открытым приложением ([`PreferencesHost`]).
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::output::{AResult, AgentError, ToolOutput};
use crate::values::Fields;

/// Пункты вкладки «Слайд‑шоу», которые уже работают (кроме экрана докладчика — он в `play start`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SlideshowPrefs {
    /// «Изменять масштаб слайдов по размеру экрана». Выключено — слайд на полном экране в своём
    /// размере (1 pt = 1 pt экрана) по центру на чёрном; больше экрана — всё равно вписан (замер K).
    pub scale_slides_to_fit: bool,
    /// «Применить к анимациям размывание движения»: движущийся объект размыт вдоль пути
    /// на длину своего сдвига за 1/60 с (замер K). У Keynote по умолчанию выключено.
    pub motion_blur: bool,
    /// «Показывать окно экрана докладчика в других приложениях»: окно докладчика видно
    /// захвату экрана (видеозвонки, запись, снимки). У Keynote по умолчанию выключено —
    /// заметки не попадают в эфир (замер K: снимок окна чёрный, с флажком — окно видно).
    pub presenter_visible_to_other_apps: bool,
    /// «Завершить презентацию после последнего слайда»: после чёрного экрана конца
    /// следующий щелчок закрывает показ. У Keynote включено, у нас по требованию автора
    /// выключено: во время эфира показ сам не закрывается.
    pub exit_after_last_slide: bool,
}

/// Поля, которые принимает `preferences set`, в порядке вкладки.
const FIELDS: [&str; 4] = ["scaleSlidesToFit", "motionBlur", "presenterVisibleToOtherApps", "exitAfterLastSlide"];

impl Default for SlideshowPrefs {
    fn default() -> Self {
        Self { scale_slides_to_fit: true, motion_blur: false, presenter_visible_to_other_apps: false, exit_after_last_slide: false }
    }
}

impl SlideshowPrefs {
    /// Из файла настроек: неизвестное и испорченное — по умолчанию.
    pub fn from_saved(v: &Value) -> Self {
        serde_json::from_value(v.clone()).unwrap_or_default()
    }
}

/// Настройки показа у приложения.
pub trait PreferencesHost: Send + Sync {
    fn slideshow(&self) -> SlideshowPrefs;
    fn set_slideshow(&self, prefs: SlideshowPrefs) -> Result<(), String>;
}

const NO_APP: &str = "preferences needs the MyKeynote app: the settings belong to it. Open MyKeynote and call preferences again";

pub(crate) fn preferences(host: Option<&dyn PreferencesHost>, f: &Fields) -> AResult<ToolOutput> {
    let mut allowed = vec!["action"];
    allowed.extend(FIELDS);
    f.allow(&allowed)?;
    let host = host.ok_or_else(|| AgentError::new(NO_APP))?;
    let given = FIELDS.iter().any(|k| f.has(k));
    let prefs = match f.str("action")?.unwrap_or("get") {
        "get" => {
            if given {
                return Err(AgentError::new("preferences get takes no values; use set"));
            }
            host.slideshow()
        }
        "set" => {
            if !given {
                return Err(AgentError::new(format!("preferences set needs one of: {}", FIELDS.join(", "))));
            }
            let mut prefs = host.slideshow();
            if let Some(v) = f.bool("scaleSlidesToFit")? {
                prefs.scale_slides_to_fit = v;
            }
            if let Some(v) = f.bool("motionBlur")? {
                prefs.motion_blur = v;
            }
            if let Some(v) = f.bool("presenterVisibleToOtherApps")? {
                prefs.presenter_visible_to_other_apps = v;
            }
            if let Some(v) = f.bool("exitAfterLastSlide")? {
                prefs.exit_after_last_slide = v;
            }
            host.set_slideshow(prefs.clone()).map_err(AgentError::new)?;
            prefs
        }
        other => return Err(AgentError::new(format!("action '{other}': use get or set"))),
    };
    Ok(ToolOutput::text_only(describe(&prefs)))
}

fn describe(p: &SlideshowPrefs) -> String {
    format!(
        "slideshow:\n  scaleSlidesToFit: {}\n  motionBlur: {}\n  presenterVisibleToOtherApps: {}\n  exitAfterLastSlide: {}",
        p.scale_slides_to_fit, p.motion_blur, p.presenter_visible_to_other_apps, p.exit_after_last_slide
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct FakeHost(std::sync::Mutex<SlideshowPrefs>);
    impl PreferencesHost for FakeHost {
        fn slideshow(&self) -> SlideshowPrefs {
            self.0.lock().unwrap().clone()
        }
        fn set_slideshow(&self, prefs: SlideshowPrefs) -> Result<(), String> {
            *self.0.lock().unwrap() = prefs;
            Ok(())
        }
    }

    fn run(host: Option<&FakeHost>, args: Value) -> AResult<ToolOutput> {
        preferences(host.map(|h| h as &dyn PreferencesHost), &Fields::of(&args, "arguments")?)
    }

    #[test]
    fn по_умолчанию_показ_после_последнего_слайда_не_закрывается() {
        assert!(!SlideshowPrefs::default().exit_after_last_slide);
        assert_eq!(SlideshowPrefs::from_saved(&json!(42)), SlideshowPrefs::default());
        assert!(SlideshowPrefs::from_saved(&json!({ "exitAfterLastSlide": true, "nope": 1 })).exit_after_last_slide);
    }

    #[test]
    fn по_умолчанию_слайды_вписаны_в_экран_как_у_keynote() {
        assert!(SlideshowPrefs::default().scale_slides_to_fit);
        assert!(SlideshowPrefs::from_saved(&json!({ "exitAfterLastSlide": true })).scale_slides_to_fit);
        assert!(!SlideshowPrefs::from_saved(&json!({ "scaleSlidesToFit": false })).scale_slides_to_fit);
    }

    #[test]
    fn агент_выключает_вписывание_слайдов() {
        let host = FakeHost(Default::default());
        assert!(run(Some(&host), json!({})).unwrap().text().contains("scaleSlidesToFit: true"));
        run(Some(&host), json!({ "action": "set", "scaleSlidesToFit": false })).unwrap();
        assert!(!host.slideshow().scale_slides_to_fit);
        assert!(!host.slideshow().exit_after_last_slide);
    }

    #[test]
    fn размывание_движения_по_умолчанию_выключено_и_агент_его_включает() {
        assert!(!SlideshowPrefs::default().motion_blur);
        assert!(SlideshowPrefs::from_saved(&json!({ "motionBlur": true })).motion_blur);
        let host = FakeHost(Default::default());
        assert!(run(Some(&host), json!({})).unwrap().text().contains("motionBlur: false"));
        run(Some(&host), json!({ "action": "set", "motionBlur": true })).unwrap();
        assert!(host.slideshow().motion_blur);
        assert!(host.slideshow().scale_slides_to_fit);
    }

    #[test]
    fn окно_докладчика_по_умолчанию_скрыто_от_других_приложений_и_агент_его_открывает() {
        assert!(!SlideshowPrefs::default().presenter_visible_to_other_apps);
        let host = FakeHost(Default::default());
        assert!(run(Some(&host), json!({})).unwrap().text().contains("presenterVisibleToOtherApps: false"));
        run(Some(&host), json!({ "action": "set", "presenterVisibleToOtherApps": true })).unwrap();
        assert!(host.slideshow().presenter_visible_to_other_apps);
        assert!(!host.slideshow().motion_blur);
    }

    #[test]
    fn агент_читает_и_меняет_настройки_показа() {
        let host = FakeHost(Default::default());
        let out = run(Some(&host), json!({})).unwrap();
        assert!(out.text().contains("exitAfterLastSlide: false"));
        run(Some(&host), json!({ "action": "set", "exitAfterLastSlide": true })).unwrap();
        assert!(host.slideshow().exit_after_last_slide);
        assert!(run(Some(&host), json!({ "action": "set" })).is_err());
        assert!(run(Some(&host), json!({ "action": "get", "exitAfterLastSlide": true })).is_err());
        assert!(run(Some(&host), json!({ "action": "set", "exitAfterLastSlide": "yes" })).is_err());
        assert!(run(Some(&host), json!({ "action": "set", "nope": true })).is_err());
        assert!(run(None, json!({})).is_err());
    }
}
