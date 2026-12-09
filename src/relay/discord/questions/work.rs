//! Work-session actions share the ops panel's application and owner gate.

use serde_json::json;

use super::{Intake, Language, Press, Runtime, log};
use crate::jobs::ops::render::work;
use crate::sys::secrets;

impl<T: Runtime> Intake<T> {
    pub(super) async fn work_press(&self, press: &Press, lang: Language) {
        if let Err(error) = self
            .rest
            .callback(
                &press.id,
                &press.token,
                json!({"type": 5, "data": {"flags": 64}}),
            )
            .await
        {
            log::info("work action not acknowledged", &[("error", &error)]);
            return;
        }
        let authorized = self
            .jobs
            .ctx()
            .config
            .borrow()
            .discord
            .owner
            .is_some_and(|owner| press.by_owner(self.application, owner));
        let data = if !authorized {
            json!({"content": crate::jobs::ops::refusal(lang)})
        } else if let Some(target) = press.custom_id.strip_prefix(work::STOP) {
            if let Some((run, key)) = target.split_once(':') {
                let result = self.lanes.stop(key, Some(run), "owner pressed Stop").await;
                self.jobs.wake_ops_panel();
                self.lanes.approvals.notify_one();
                let text = match result {
                    Ok(outcome) if outcome == "already stopped" => match lang {
                        Language::Korean => "이미 끝난 작업 세션입니다.".into(),
                        Language::English => "This work session has already ended.".into(),
                    },
                    Ok(_) => match lang {
                        Language::Korean => "작업을 중지했습니다. 대화와 파일은 보관했으며, reopen으로 이어갈 수 있습니다.".into(),
                        Language::English => "Work stopped. The conversation and files are kept for reopen.".into(),
                    },
                    Err(why) => secrets::mask(&why).into_owned(),
                };
                json!({"content": text})
            } else {
                json!({"content": match lang {
                    Language::Korean => "이 중지 버튼은 유효하지 않습니다.",
                    Language::English => "This stop button is invalid.",
                }})
            }
        } else if let Some(id) = press.custom_id.strip_prefix(work::CONFIRM) {
            let result = self.lanes.confirm_proof(id).await;
            self.jobs.wake_ops_panel();
            self.lanes.approvals.notify_one();
            let text = match result {
                Ok(_) => match lang {
                    Language::Korean => "확인했습니다.".into(),
                    Language::English => "Confirmed.".into(),
                },
                Err(why) => secrets::mask(&why).into_owned(),
            };
            json!({"content": text})
        } else if let Some(offset) = press
            .custom_id
            .strip_prefix(work::LIST)
            .and_then(|s| s.parse().ok())
        {
            let counts = self.lanes.ops_counts().await;
            match counts.work_error {
                Some(why) => json!({"content": secrets::mask(&why)}),
                None => work::page(&counts.work, offset, lang),
            }
        } else {
            json!({"content": match lang {
                Language::Korean => "이 작업 세션 페이지는 유효하지 않습니다.",
                Language::English => "This work-session page is invalid.",
            }})
        };
        if let Err(error) = self
            .rest
            .edit_original(self.application, &press.token, data)
            .await
        {
            log::warn("work action result not posted", &[("error", &error)]);
        }
    }
}
