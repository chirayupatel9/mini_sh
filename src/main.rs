use std::env;
use std::borrow::Cow::{self, Borrowed};
use std::process::{Command, Stdio};

use rustyline::{Editor, Config, CompletionType};
use rustyline::highlight::{Highlighter, MatchingBracketHighlighter};
use rustyline::completion::{Completer, FilenameCompleter, Pair};
use rustyline::hint::{Hinter, HistoryHinter};
use rustyline::validate::Validator;
use rustyline::Helper;

struct ShellHelper {
    completer: FilenameCompleter,
    hinter: HistoryHinter,
    highlighter: MatchingBracketHighlighter,
}
impl Completer for ShellHelper {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &rustyline::Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        self.completer.complete(line, pos, _ctx)
    }
}

impl Hinter for ShellHelper {
    type Hint = String;

    fn hint(&self, line: &str, _pos: usize, _ctx: &rustyline::Context<'_>) -> Option<String> {
        self.hinter.hint(line, _pos, _ctx)
    }
}

impl Highlighter for ShellHelper {}
impl Validator for ShellHelper {}
impl Helper for ShellHelper {}

fn main() {
    let config = Config::builder()
    .completion_type(CompletionType::List)
    .build();

    let helper = ShellHelper {
        completer: FilenameCompleter::new(),
        hinter: HistoryHinter {},
        highlighter: MatchingBracketHighlighter::new(),
    };

    let mut rl = Editor::with_config(config).unwrap();
    rl.set_helper(Some(helper));

    // Load history from file (optional)
    let _ = rl.load_history("history.txt");

    println!("clear;\nWelcome to the Rusty Shell\n");
    loop {
        let path = env::current_dir().unwrap();
        let prompt = format!("{}> ", path.display());

        let readline = rl.readline(&prompt);
        match readline {
            Ok(line) => {
                let input = line.trim();

                if input.is_empty() {
                    continue;
                }

                if input == "exit" {
                    break;
                }

                rl.add_history_entry(input);
                
                if input.contains('|') {
                    handle_pipe(input);
                    continue;
                }
                let mut parts = input.split_whitespace();
                let cmd = parts.next().unwrap();
                let args: Vec<&str> = parts.collect();

                // Handle built-in 'cd'
                if cmd == "cd" {
                    let new_dir = args.get(0).map(|s| *s).unwrap_or("/");
                    if let Err(e) = env::set_current_dir(new_dir) {
                        eprintln!("cd error: {}", e);
                    }
                    continue;
                }

                // Spawn other commands
                let result = Command::new(cmd)
                    .args(args)
                    .output();

                match result {
                    Ok(output) => {
                        if !output.stdout.is_empty() {
                            print!("{}", String::from_utf8_lossy(&output.stdout));
                        }
                        if !output.stderr.is_empty() {
                            eprint!("{}", String::from_utf8_lossy(&output.stderr));
                        }
                    }
                    Err(e) => {
                        eprintln!("Failed to run command '{}': {}", cmd, e);
                    }
                }
            }

            // Ctrl+C or Ctrl+D handling
            Err(rustyline::error::ReadlineError::Interrupted)
            | Err(rustyline::error::ReadlineError::Eof) => {
                println!("Exiting...");
                break;
            }

            Err(err) => {
                eprintln!("Error reading input: {}", err);
                break;
            }
        }
    }

    // Save history on exit
    let _ = rl.save_history("history.txt");
}


fn handle_pipe(input: &str) {
    let parts: Vec<&str> = input.split('|').map(str::trim).collect();
    if parts.len() != 2 {
        eprintln!("Only single pipe supported.");
        return;
    }

    let left = parts[0];
    let right = parts[1];

    let mut left_parts = left.split_whitespace();
    let left_cmd = left_parts.next().unwrap();
    let left_args: Vec<&str> = left_parts.collect();

    let mut right_parts = right.split_whitespace();
    let right_cmd = right_parts.next().unwrap();
    let right_args: Vec<&str> = right_parts.collect();

    // spawn left command with stdout piped
    let left_child = Command::new(left_cmd)
        .args(left_args)
        .stdout(Stdio::piped())
        .spawn();

    let mut left_child = match left_child {
        Ok(child) => child,
        Err(e) => {
            eprintln!("Failed to run '{}': {}", left_cmd, e);
            return;
        }
    };

    // use its stdout as stdin for right command
    let right_output = Command::new(right_cmd)
        .args(right_args)
        .stdin(Stdio::from(left_child.stdout.take().unwrap()))
        .output();

    match right_output {
        Ok(output) => {
            if !output.stdout.is_empty() {
                print!("{}", String::from_utf8_lossy(&output.stdout));
            }
            if !output.stderr.is_empty() {
                eprint!("{}", String::from_utf8_lossy(&output.stderr));
            }
        }
        Err(e) => {
            eprintln!("Pipe failed: {}", e);
        }
    }

    // Wait for left child to finish
    let _ = left_child.wait();
}
