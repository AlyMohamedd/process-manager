use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessExt, Signal, System, SystemExt, CpuExt};

static mut REFRESH_DELAY_MS: u64 = 1000;

fn get_user_input(prompt: &str) -> String {
    print!("{}", prompt);
    io::stdout().flush().unwrap();
    let mut input = String::new();
    io::stdin().read_line(&mut input).expect("Failed to read line");
    input.trim().to_string()
}

fn main() {
    loop {
        println!("\n== Linux Process Manager ==");
        println!("1. View all processes (basic table)");
        println!("2. Search, sort, and manage processes");
        println!("3. View process tree");
        println!("4. Quick system overview");
        println!("5. Change refresh rate");
        println!("6. Track process usage to file");
        println!("7. Exit");

        let choice = get_user_input("Enter your choice: ");

        match choice.as_str() {
            "1" => show_basic_table(),
            "2" => show_filtered_detailed_table_and_manage(),
            "3" => view_process_tree(),
            "4" => show_system_overview(),
            "5" => change_refresh_rate(),
            "6" => track_process_to_file(),
            "7" => {
                println!("Goodbye!");
                break;
            }
            _ => println!("Invalid choice. Please enter 1–7."),
        }
    }
}

fn change_refresh_rate() {
    let new_rate = get_user_input("Enter new refresh rate in milliseconds (0 to freeze): ");
    if let Ok(ms) = new_rate.parse::<u64>() {
        unsafe {
            REFRESH_DELAY_MS = ms;
        }
        if ms == 0 {
            println!("Auto-refresh is now frozen.");
        } else {
            println!("Auto-refresh set to every {}ms.", ms);
        }
    } else {
        println!("Invalid input. Refresh rate unchanged.");
    }
}

fn show_basic_table() {
    let (tx, rx) = channel();

    thread::spawn(move || {
        loop {
            let mut buffer = String::new();
            if io::stdin().read_line(&mut buffer).is_ok() && buffer.trim() == "q" {
                let _ = tx.send(());
                break;
            }
        }
    });

    loop {
        let mut system = System::new_all();
        system.refresh_all();

        let processes: Vec<_> = system.processes().values().collect();

        println!("\n{:<8} {:<30} {:<10}", "PID", "Name", "Status");
        for p in &processes {
            println!("{:<8} {:<30} {:?}", p.pid(), p.name(), p.status());
        }

        println!("\n[Press 'q' then Enter to exit table view]");

        if rx.try_recv().is_ok() {
            break;
        }

        unsafe {
            if REFRESH_DELAY_MS == 0 {
                break;
            }
            thread::sleep(Duration::from_millis(REFRESH_DELAY_MS));
        }

        print!("\x1B[2J\x1B[1;1H"); // Clear screen
    }
}

fn show_filtered_detailed_table_and_manage() {
    let mut system = System::new_all();
    system.refresh_all();

    let processes: Vec<_> = system.processes().values().collect();

    let filter_term = get_user_input("\nEnter process name or PID to filter (leave empty to show all): ");

    let mut filtered: Vec<_> = if filter_term.is_empty() {
        processes.clone()
    } else if let Ok(pid_val) = filter_term.parse::<u32>() {
        let target_pid = Pid::from(pid_val as usize);
        processes
            .into_iter()
            .filter(|p| p.pid() == target_pid)
            .collect()
    } else {
        let term_lower = filter_term.to_lowercase();
        processes
            .into_iter()
            .filter(|p| p.name().to_lowercase().contains(&term_lower))
            .collect()
    };

    println!("\nSort by:");
    println!("1. PID");
    println!("2. Name");
    println!("3. Status");
    println!("4. CPU Usage");
    println!("5. Memory Usage");
    let sort_choice = get_user_input("Enter your sort option (1–5): ");

    match sort_choice.as_str() {
        "1" => filtered.sort_by_key(|p| p.pid()),
        "2" => filtered.sort_by(|a, b| a.name().to_lowercase().cmp(&b.name().to_lowercase())),
        "3" => filtered.sort_by(|a, b| format!("{:?}", a.status()).cmp(&format!("{:?}", b.status()))),
        "4" => filtered.sort_by(|a, b| b.cpu_usage().partial_cmp(&a.cpu_usage()).unwrap_or(std::cmp::Ordering::Equal)),
        "5" => filtered.sort_by(|a, b| b.memory().cmp(&a.memory())),
        _ => println!("Invalid sort option. Defaulting to sort by PID."),
    }

    println!(
        "\n{:<8} {:<30} {:<10} {:>10} {:>10}",
        "PID", "Name", "Status", "CPU (%)", "Memory (MB)"
    );
    if filtered.is_empty() {
        println!("No processes matched your search.");
        return;
    }

    for p in &filtered {
        let mem_mb = p.memory() as f64 / 1024.0;
        println!(
            "{:<8} {:<30} {:<10} {:>10.2} {:>10.2}",
            p.pid(),
            p.name(),
            format!("{:?}", p.status()),
            p.cpu_usage(),
            mem_mb
        );
    }

    let action = get_user_input("\nWould you like to manage a process? (y/n): ");
    if action.to_lowercase() != "y" {
        return;
    }

    let pid_input = get_user_input("Enter PID of the process to manage: ");
    if let Ok(pid_val) = pid_input.parse::<u32>() {
        let target_pid = Pid::from(pid_val as usize);

        println!("Select action:");
        println!("1. Kill");
        println!("2. Suspend (Stop)");
        println!("3. Resume (Continue)");
        println!("4. Restart (Kill + Relaunch by name)");
        println!("5. Change Priority (Nice value)");
        let action_choice = get_user_input("Enter your choice (1–5): ");

        let mut system = System::new_all();
        system.refresh_all();

        match system.process(target_pid) {
            Some(process) => match action_choice.as_str() {
                "1" => {
                    if process.kill_with(Signal::Kill).unwrap_or(false) {
                        println!("Process killed.");
                    } else {
                        println!("Failed to kill process.");
                    }
                }
                "2" => {
                    if process.kill_with(Signal::Stop).unwrap_or(false) {
                        println!("Process suspended.");
                    } else {
                        println!("Failed to suspend process.");
                    }
                }
                "3" => {
                    if process.kill_with(Signal::Continue).unwrap_or(false) {
                        println!("Process resumed.");
                    } else {
                        println!("Failed to resume process.");
                    }
                }
                "4" => {
                    let name = process.name().to_string();
                    if process.kill_with(Signal::Kill).unwrap_or(false) {
                        println!("Process killed. Attempting to restart...");
                        match std::process::Command::new(name).spawn() {
                            Ok(_) => println!("Process restarted."),
                            Err(_) => println!("Failed to restart process."),
                        }
                    } else {
                        println!("Failed to kill process.");
                    }
                }
                "5" => {
                    let nice_value_input = get_user_input("Enter new nice value (-20 to 19): ");
                    if let Ok(nice_val) = nice_value_input.parse::<i32>() {
                        let output = std::process::Command::new("renice")
                            .arg(nice_val.to_string())
                            .arg("-p")
                            .arg(pid_val.to_string())
                            .output();

                        match output {
                            Ok(result) if result.status.success() => {
                                println!("Priority change command executed.");
                                let check = std::process::Command::new("ps")
                                    .args(&["-o", "pid,nice,comm", "-p", &pid_val.to_string()])
                                    .output();
                                match check {
                                    Ok(out) => {
                                        println!("\nUpdated Priority:");
                                        println!("{}", String::from_utf8_lossy(&out.stdout));
                                    }
                                    Err(e) => println!("Priority changed, but failed to check new value: {}", e),
                                }
                            }
                            Ok(result) => println!(
                                "Failed to change priority:\n{}",
                                String::from_utf8_lossy(&result.stderr)
                            ),
                            Err(e) => println!("Error executing renice: {}", e),
                        }
                    } else {
                        println!("Invalid nice value.");
                    }
                }
                _ => println!("Invalid action."),
            },
            None => println!("No process found with PID {}", pid_val),
        }
    } else {
        println!("Invalid PID.");
    }
}

fn view_process_tree() {
    let mut system = System::new_all();
    system.refresh_all();

    let processes = system.processes();
    let mut tree: HashMap<Pid, Vec<Pid>> = HashMap::new();

    for (&pid, process) in processes {
        if let Some(parent_pid) = process.parent() {
            tree.entry(parent_pid).or_default().push(pid);
        }
    }

    println!("\n== Process Tree ==");
    print_process_branch(Pid::from(1), 0, &tree, &processes);
}

fn print_process_branch(
    pid: Pid,
    depth: usize,
    tree: &HashMap<Pid, Vec<Pid>>,
    processes: &HashMap<Pid, sysinfo::Process>,
) {
    if let Some(proc) = processes.get(&pid) {
        println!("{}{} (PID {})", " ".repeat(depth * 2), proc.name(), pid);
        if let Some(children) = tree.get(&pid) {
            for child_pid in children {
                print_process_branch(*child_pid, depth + 1, tree, processes);
            }
        }
    }
}

fn show_system_overview() {
    let mut system = System::new_all();
    system.refresh_all();

    let total_memory = system.total_memory();
    let used_memory = system.used_memory();
    let cpu_usage = system.global_cpu_info().cpu_usage();

    let processes = system.processes();

    let mut status_count: HashMap<String, usize> = HashMap::new();
    for process in processes.values() {
        let status = format!("{:?}", process.status());
        *status_count.entry(status).or_insert(0) += 1;
    }

    println!("\n== System Overview ==");
    println!("Total Memory   : {:.2} MB", total_memory as f64 / 1024.0);
    println!("Used Memory    : {:.2} MB", used_memory as f64 / 1024.0);
    println!("CPU Usage      : {:.2}%", cpu_usage);
    println!("Total Processes: {}", processes.len());
    println!("Process Status Breakdown:");
    for (status, count) in status_count {
        println!("  {}: {}", status, count);
    }
}

fn track_process_to_file() {
    let pid_input = get_user_input("Enter PID to track: ");
    let pid_val = match pid_input.parse::<u32>() {
        Ok(v) => Pid::from(v as usize),
        Err(_) => {
            println!("Invalid PID");
            return;
        }
    };

    let filename = format!("usage_pid_{}.log", pid_val);
    let mut file = match OpenOptions::new().create(true).append(true).open(&filename) {
        Ok(f) => f,
        Err(e) => {
            println!("Failed to open file: {}", e);
            return;
        }
    };

    let duration_input = get_user_input("Track for how many seconds? ");
    let total_secs = match duration_input.parse::<u64>() {
        Ok(v) => v,
        Err(_) => {
            println!("Invalid duration");
            return;
        }
    };

    println!("Tracking PID {} for {} seconds...", pid_val, total_secs);

    let start_time = Instant::now();
    let mut system = System::new_all();

    while start_time.elapsed().as_secs() < total_secs {
        system.refresh_process(pid_val);
        if let Some(proc) = system.process(pid_val) {
            let entry = format!(
                "Time: {:.2?}, CPU: {:.2}%, Memory: {:.2} MB\n",
                start_time.elapsed(),
                proc.cpu_usage(),
                proc.memory() as f64 / 1024.0
            );
            print!("{}", entry);
            let _ = file.write_all(entry.as_bytes());
        } else {
            let _ = file.write_all(b"Process not found\n");
            break;
        }
        thread::sleep(Duration::from_secs(1));
    }
    println!("Done. Usage saved to {}", filename);
}
