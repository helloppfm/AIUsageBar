use crate::usage::Status;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Language {
    Korean,
    #[default]
    English,
}

impl Language {
    pub fn pick<T>(self, korean: T, english: T) -> T {
        match self {
            Self::Korean => korean,
            Self::English => english,
        }
    }

    pub fn title(self) -> &'static str {
        self.pick("AI Usage Bar · 사용량", "AI Usage Bar · Usage")
    }

    pub fn period(self, label: &'static str) -> &'static str {
        if label == "limit" {
            self.pick("한도", "Limit")
        } else {
            label
        }
    }

    pub fn status(self, status: Status) -> &'static str {
        match status {
            Status::Ready => self.pick("유효한 한도 기록 없음", "No current limit data"),
            Status::Loading => self.pick("한도 조회 중…", "Checking limits…"),
            Status::Unavailable => self.pick("지원되는 한도 정보 없음", "No supported limits"),
            Status::NoCli => self.pick("CLI를 찾을 수 없음", "CLI not found"),
            Status::Failed => self.pick("한도 조회 실패", "Could not load limits"),
            Status::Timeout => self.pick("조회 시간 초과", "Request timed out"),
            Status::Ineligible => self.pick("계정 자격 확인 필요", "Check account eligibility"),
            Status::Unsupported => self.pick(
                "현재 CLI에서 한도 조회 불가",
                "Limits unavailable in this CLI",
            ),
        }
    }

    pub fn countdown(self, minutes: u64, compact: bool) -> String {
        let hours = minutes / 60;
        if hours < 24 {
            let time = format!("{hours}:{:02}", minutes % 60);
            if compact {
                time
            } else {
                format!("{time} {}", self.pick("남음", "left"))
            }
        } else if compact {
            format!("{}d {}h", hours / 24, hours % 24)
        } else {
            match self {
                Self::Korean => format!("{}일 {}시간 남음", hours / 24, hours % 24),
                Self::English => format!("{}d {}h left", hours / 24, hours % 24),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Language::*;
    #[test]
    fn countdown_formats() {
        assert_eq!(Korean.countdown(225, false), "3:45 남음");
        assert_eq!(Korean.countdown(1, true), "0:01");
        assert_eq!(Korean.countdown(1439, false), "23:59 남음");
        assert_eq!(Korean.countdown(1440, false), "1일 0시간 남음");
        assert_eq!(Korean.countdown(3120, false), "2일 4시간 남음");
        assert_eq!(Korean.countdown(3120, true), "2d 4h");
        assert_eq!(English.countdown(225, false), "3:45 left");
        assert_eq!(English.countdown(3120, false), "2d 4h left");
        assert_eq!(English.countdown(3120, true), "2d 4h");
    }
}
