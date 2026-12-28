//! Date-dependent widget data. All functions use the render date, never the wall clock.
use chinese_lunisolar_calendar::{ChineseVariant::Simple, LunisolarDate};
use chrono::{Datelike, NaiveDate};

pub struct DailyText {
    pub heading: String,
    pub value: String,
}

pub fn lunar(date: NaiveDate, zodiac: bool) -> DailyText {
    let Ok(lunar) = LunisolarDate::from_date(date) else {
        return DailyText {
            heading: "农历".into(),
            value: "日期超出范围".into(),
        };
    };
    let year = lunar.to_lunar_year();
    let heading = if zodiac {
        format!("农历   ·   {}{}年", year, year.to_zodiac().to_str(Simple))
    } else {
        format!("农历   ·   {year}年")
    };
    DailyText {
        heading,
        value: format!(
            "{}{}",
            lunar.to_lunar_month().to_str(Simple),
            lunar.to_lunar_day().to_str()
        ),
    }
}

// China State Council holiday notices. Source links and coverage in docs/widgets.md.
// Store closed intervals to distinguish a holiday break from the festival date.
const BREAKS: &[(i32, u32, u32, u32, &str)] = &[
    (2026, 1, 1, 3, "元旦"),
    (2026, 2, 15, 23, "春节"),
    (2026, 4, 4, 6, "清明节"),
    (2026, 5, 1, 5, "劳动节"),
    (2026, 6, 19, 21, "端午节"),
    (2026, 9, 25, 27, "中秋节"),
    (2026, 10, 1, 7, "国庆节"),
    (2027, 1, 1, 3, "元旦"),
    (2027, 2, 5, 13, "春节"),
    (2027, 4, 3, 5, "清明节"),
    (2027, 5, 1, 5, "劳动节"),
    (2027, 6, 9, 9, "端午节"),
    (2027, 9, 15, 15, "中秋节"),
    (2027, 10, 1, 7, "国庆节"),
];

const WORKDAYS: &[(i32, u32, u32)] = &[
    (2026, 1, 4),
    (2026, 2, 14),
    (2026, 2, 28),
    (2026, 5, 9),
    (2026, 9, 20),
    (2026, 10, 10),
    (2027, 1, 31),
    (2027, 2, 14),
    (2027, 5, 8),
    (2027, 9, 26),
    (2027, 10, 9),
];

#[derive(PartialEq, Debug)]
pub enum DayStatus {
    Off(&'static str),
    Makeup,
    Ordinary,
    Unknown,
}

pub fn status(date: NaiveDate) -> DayStatus {
    let (y, m, d) = (date.year(), date.month(), date.day());
    if WORKDAYS.contains(&(y, m, d)) {
        return DayStatus::Makeup;
    }
    for &(year, month, start, end, name) in BREAKS {
        if (year, month) == (y, m) && (start..=end).contains(&d) {
            return DayStatus::Off(name);
        }
    }
    if BREAKS.iter().any(|x| x.0 == y) {
        DayStatus::Ordinary
    } else {
        DayStatus::Unknown
    }
}

pub fn holiday(date: NaiveDate) -> DailyText {
    let heading = match status(date) {
        DayStatus::Makeup => "今天补班",
        DayStatus::Ordinary => "下一次放假",
        DayStatus::Off(name) => {
            let (_, _, start, end, _) = BREAKS
                .iter()
                .find(|&&(y, m, s, e, _)| {
                    (date.year(), date.month()) == (y, m) && (s..=e).contains(&date.day())
                })
                .unwrap();
            return DailyText {
                heading: format!("今天放假   ·   共 {} 天", end - start + 1),
                value: format!("{name}假期"),
            };
        }
        DayStatus::Unknown => {
            return DailyText {
                heading: format!("{} 年节假日", date.year()),
                value: "暂无放假安排".into(),
            }
        }
    };
    for &(year, month, start, _, name) in BREAKS {
        let first = NaiveDate::from_ymd_opt(year, month, start).unwrap();
        if first > date {
            return DailyText {
                heading: format!("{heading}   ·   {month} 月 {start} 日"),
                value: format!("{name}还有 {} 天", (first - date).num_days()),
            };
        }
    }
    DailyText {
        heading: if status(date) == DayStatus::Makeup {
            "今天补班"
        } else {
            "本年假期已结束"
        }
        .into(),
        value: "下年安排待更新".into(),
    }
}

const QUOTES: &[&str] = &[
    "今天，留一点时间看云。",
    "把想做的事，先做十分钟。",
    "路灯亮起时，也记得抬头看看月亮。",
    "给不着急的事，也留个位置。",
    "等水烧开的时候，伸个懒腰。",
    "做完一件小事，再想下一件。",
    "日子很长，走慢些也能看见春天。",
    "在忙碌的缝隙里，种一小片花园。",
    "偶尔绕个远路，看看河边的树。",
    "出门前，记得把好奇心带上。",
    "今天的空白，也可以留给自己。",
    "把手机放远一点，把窗户打开一点。",
    "先写下第一行，故事就有了开头。",
    "去见想见的人，趁晚风还暖。",
    "给明天的自己，留一张小纸条。",
    "再普通的一天，也有独一份的晚霞。",
    "把答案放一放，先去散个步。",
    "为刚刚完成的事，认真画一个勾。",
    "走到窗前，让眼睛去远处旅行。",
    "今天的风，适合吹散一点烦恼。",
    "把大计划折小，放进今天。",
    "试着记住，今天第一次笑是为了什么。",
    "在熟悉的路上，找一个新细节。",
    "慢慢把喜欢的事，过成平常。",
    "想不清楚的时候，先好好吃饭。",
    "天色还早，给自己泡杯热茶。",
    "把清晨最安静的十分钟留给自己。",
    "找一首老歌，陪你走完今天的路。",
    "给认真的自己，放一个小小的假。",
    "记下一件今天值得再想起的事。",
    "走过的每一步，都让远方近了一点。",
];

pub fn quote(date: NaiveDate, custom: &str, offset: u32) -> &str {
    let custom: Vec<_> = custom
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let lines = if custom.is_empty() { QUOTES } else { &custom };
    let index =
        (i64::from(date.num_days_from_ce()) + i64::from(offset)).rem_euclid(lines.len() as i64);
    lines[index as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn day(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn follows_lunar_year_and_leap_month() {
        let new_year = lunar(day("2026-02-17"), true);
        assert!(new_year.heading.contains("丙午马年"));
        assert_eq!(new_year.value, "正月初一");
        assert!(lunar(day("2026-02-16"), true).heading.contains("蛇年"));
        assert_eq!(lunar(day("2025-07-25"), false).value, "闰六月初一");
        assert_eq!(lunar(day("2027-02-06"), false).value, "正月初一");
    }

    #[test]
    fn holidays_cover_breaks_makeup_days_and_new_year() {
        assert_eq!(status(day("2026-02-14")), DayStatus::Makeup);
        assert_eq!(status(day("2026-02-23")), DayStatus::Off("春节"));
        assert_eq!(status(day("2026-02-24")), DayStatus::Ordinary);
        assert_eq!(holiday(day("2026-12-28")).value, "元旦还有 4 天");
        assert!(holiday(day("2027-01-31")).heading.contains("补班"));
        assert_eq!(status(day("2027-09-15")), DayStatus::Off("中秋节"));
        assert_eq!(status(day("2027-09-16")), DayStatus::Ordinary);
        assert_eq!(status(day("2028-02-01")), DayStatus::Unknown);
        assert!(holiday(day("2027-12-31")).value.contains("待更新"));
    }

    #[test]
    fn quotes_rotate_across_year_end_and_skip_blank_lines() {
        let d = day("2026-12-31");
        for input in ["", " \n ", "甲\n\n 乙 "] {
            assert!(!quote(d, input, 0).is_empty());
            assert_ne!(quote(d, input, 0), quote(d, input, 1));
            assert_eq!(quote(d, input, 1), quote(d.succ_opt().unwrap(), input, 0));
        }
    }
}
