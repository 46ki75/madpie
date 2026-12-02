use std::io::{self, IsTerminal, Write};

use anstyle::AnsiColor;
use chrono::Local;
use clap::ColorChoice;
use comfy_table::{ColumnConstraint, ContentArrangement, Table, presets::NOTHING};
use madpie_core::{Deadline, Priority, Status, Task};

const HEADER: [&str; 5] = ["ID", "STATUS", "PRIORITY", "DUE", "TITLE"];

pub(crate) fn print(tasks: &[Task], color: ColorChoice) -> io::Result<()> {
    let stdout = io::stdout();
    let terminal = stdout.is_terminal();
    let highlight = match color {
        ColorChoice::Always => true,
        ColorChoice::Never => false,
        ColorChoice::Auto => {
            terminal && anstream::AutoStream::choice(&stdout) != anstream::ColorChoice::Never
        }
    };
    let now = Local::now();
    let rows = tasks.iter().map(|task| {
        let mut status = task.status.to_string();
        let mut priority = task.priority.to_string();
        let mut due = due_label(task.due);
        if highlight {
            if task.status == Status::Blocked {
                status = paint(status, AnsiColor::Yellow);
            }
            if task.priority == Priority::Urgent {
                priority = paint(priority, AnsiColor::Red);
            }
            if !task.status.is_resolved() && task.due.is_some_and(|due| due.is_past_at(now)) {
                due = paint(due, AnsiColor::Red);
            }
        }
        let title = if terminal {
            task.title.replace(char::is_control, " ")
        } else {
            task.title.replace(['\t', '\n', '\r'], " ")
        };
        [task.id.to_string(), status, priority, due, title]
    });

    let mut out = anstream::AutoStream::always(stdout).lock();
    if terminal {
        let mut table = Table::new();
        fill_table(&mut table, rows);
        for line in table.lines() {
            writeln!(out, "{}", line.trim_end())?;
        }
    } else {
        writeln!(out, "{}", HEADER.join("\t"))?;
        for row in rows {
            writeln!(out, "{}", row.join("\t"))?;
        }
    }
    Ok(())
}

fn fill_table(table: &mut Table, rows: impl Iterator<Item = [String; 5]>) {
    let width = table.width().filter(|&width| width > 0).unwrap_or(80);
    table
        .load_style(NOTHING)
        .set_width(width)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(HEADER)
        .add_rows(rows);
    // On very narrow terminals even the short metadata columns need to wrap.
    if width >= 48 {
        table.set_constraints([ColumnConstraint::ContentWidth; 3]);
    }
}

fn paint(value: String, color: AnsiColor) -> String {
    let style = color.on_default();
    format!("{style}{value}{style:#}")
}

pub(crate) fn due_label(due: Option<Deadline>) -> String {
    due.map(|value| value.to_string())
        .unwrap_or_else(|| "-".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_table_preserves_labels_and_wraps_the_title() {
        let title = "Prepare a draft of the migration plan before the next team meeting";
        let row = ["1", "in-progress", "medium", "2028-02-29T23:59:59Z", title].map(str::to_owned);
        let mut table = Table::new();
        fill_table(table.set_width(48), std::iter::once(row));
        let output = table.trim_fmt();
        let lines: Vec<_> = output.lines().collect();
        assert!(lines.len() > 2, "{output}");
        assert!(lines.iter().all(|line| line.len() <= 48), "{output}");
        assert!(!output.contains(['\t', '|']), "{output}");
        assert!(lines[1].contains("in-progress") && lines[1].contains("medium"));
        let start = lines[0].find("TITLE").expect("title column");
        assert_eq!(
            lines[1..]
                .iter()
                .flat_map(|line| line[start..].split_whitespace())
                .collect::<String>(),
            title.replace(' ', "")
        );
    }
}
