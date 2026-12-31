mod annotations;
mod classic;
mod demo;
mod export;
mod local;
mod project;
mod review;

use std::process::ExitCode;

const HELP: &str = "ImageGrid Next — local selection tools

Usage: imagegrid-next [--help | --version | demo [ID] | review [actions...] | project ...]

  demo [ID]        Compare two selections in memory (01–12, default 06)
  review           Try navigation and undo in a temporary interview session
  project create DIR ID TITLE      Create a new local project
  project info DIR                 Inspect metadata without writing
  project rename DIR REV TITLE     Update the title at the expected revision
  import DIR OP_ID PATH...         Copy JPEG, PNG or JSON transcript inputs
  items DIR                        List cards in source order
  selection create DIR ID [NAME]   Start an independent selection
  selection list DIR               List selections and saved focus
  focus DIR SELECTION [ITEM]       Switch selection or focus an item
  show DIR SELECTION               Inspect ribbon membership and order
  annotate DIR SELECTION ITEM JSON Replace private tags, bookmark and notes
  order DIR SELECTION RIBBON ID... Set presentation order for a complete ribbon
  filter DIR SELECTION TAG         Show only matching cards
  neighbors DIR SELECTION ITEM     Compare ribbon and source neighbors
  move DIR SELECTION RIBBON ID...  Move one or more items as one edit
  undo DIR SELECTION               Reverse the last edit in that selection
  redo DIR SELECTION               Reapply the last undone edit
  export DIR SELECTION RIBBON DEST [--originals | --list] [--presentation]  Deliver the selected items
  classic revisions SHOOT          List revision cutoffs without writing
  classic preview SHOOT DATE       Describe the selected Classic 3.1 revision
  classic import SHOOT DATE DEST   Import into an unused directory outside the shoot
  classic source DIR               Read the preserved Classic layout and ID mapping
  history DIR ITEM DEST            Seal a private archive with a readable lineage
  restore-history ARCHIVE DEST     Verify and restore into a fresh instance
  portable DIR DEST                Copy the private project into a new instance
  verify DIR                       Check originals and report unfinished files

  Local commands print JSON. Prefix project commands with --json for JSON.
  Prefix move, annotate, order, undo or redo with --id TOKEN --revision REV for a retryable edit.
  Use material, candidates or final as RIBBON. See docs/cli.md.
  -h, --help       Show this help
  -V, --version    Show the version";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => println!("{HELP}"),
        [arg] if arg == "--help" || arg == "-h" => println!("{HELP}"),
        [arg] if arg == "--version" || arg == "-V" => {
            println!("imagegrid-next {}", env!("CARGO_PKG_VERSION"))
        }
        [arg, rest @ ..] if arg == "project" => return project::run(rest),
        [arg, actions @ ..] if arg == "review" => return review::run(actions),
        [arg] if arg == "demo" => demo::run(5),
        [arg, id] if arg == "demo" => {
            let Some(index) = demo::IDS.iter().position(|&i| id == i) else {
                eprintln!("Choose a demo item from 01 through 12.");
                return ExitCode::from(2);
            };
            demo::run(index);
        }
        [arg, rest @ ..] if arg == "--json" => return local::run(rest),
        _ => return local::run(&args),
    }
    ExitCode::SUCCESS
}
