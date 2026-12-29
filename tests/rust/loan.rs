use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Date {
    year: i32,
    month: u32,
    day: u32,
}

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn month_len(y: i32, m: u32) -> u32 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    fn ordinal(self) -> i64 {
        let y = i64::from(self.year) - 1;
        let before: u32 = (1..self.month).map(|m| month_len(self.year, m)).sum();
        y * 365 + y / 4 - y / 100 + y / 400 + i64::from(before + self.day)
    }

    fn weekday(self) -> &'static str {
        WEEKDAYS[((self.ordinal() - 1) % 7) as usize]
    }

    fn add_months(self, n: u32) -> Date {
        let total = self.month - 1 + n;
        let year = self.year + (total / 12) as i32;
        let month = total % 12 + 1;
        Date { year, month, day: self.day.min(month_len(year, month)) }
    }

    fn next_business_day(mut self) -> Date {
        while matches!(self.weekday(), "Sat" | "Sun") {
            self.day += 1;
            if self.day > month_len(self.year, self.month) {
                self.day = 1;
                self = self.add_months(1);
            }
        }
        self
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

fn main() {
    let start = Date { year: 2027, month: 1, day: 31 };
    let mut balance: i64 = 1_200_000;
    let annual_bps = 725;
    let payment = 105_000;
    println!("Loan of {}.{:02} from {start}", balance / 100, balance % 100);
    println!("{:>2} {:<10} {:<3} {:>5} {:>9} {:>10}", "#", "due", "day", "days", "interest", "balance");

    let mut previous = start;
    let mut total_interest = 0;
    for n in 1.. {
        let due = start.add_months(n).next_business_day();
        let days = due.ordinal() - previous.ordinal();
        let interest = (balance * annual_bps * days + 1_825_000) / 3_650_000;
        total_interest += interest;
        balance += interest;
        balance -= payment.min(balance);
        println!(
            "{n:>2} {due} {} {days:>5} {:>9.2} {:>10.2}",
            due.weekday(),
            interest as f64 / 100.0,
            balance as f64 / 100.0
        );
        previous = due;
        if balance == 0 || n >= 24 {
            break;
        }
    }
    println!("total interest: {:.2}", total_interest as f64 / 100.0);
    println!("finished {} days after start", previous.ordinal() - start.ordinal());
}
