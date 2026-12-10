use clap::{Args, Parser, Subcommand, ValueEnum, error::ErrorKind};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self, Command},
};

const TARGET: &str = "riscv64gc-unknown-none-elf";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Debug, Parser)]
#[command(
    name = "xtask",
    bin_name = "cargo xtask",
    about = "Build and run oxide-kernel"
)]
#[command(
    after_help = "VisionFive 2's load address is provisional; no board boot workflow is provided."
)]
struct Cli {
    #[command(subcommand)]
    command: Task,
}

impl Cli {
    fn validate(&self) -> std::result::Result<(), clap::Error> {
        if matches!(&self.command, Task::Run(options) if options.platform != Platform::QemuVirt) {
            return Err(clap::Error::raw(
                ErrorKind::ValueValidation,
                "run is only supported for qemu-virt; VisionFive 2 boot support is not implemented",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Subcommand)]
enum Task {
    /// Build ELF and raw binary artifacts in dist/<platform>/<profile>/.
    Build(Options),
    /// Build and launch QEMU (qemu-virt only).
    Run(Options),
}

#[derive(Debug, Args, PartialEq)]
struct Options {
    /// Board/platform linker configuration to use.
    #[arg(long, value_enum, default_value = "qemu-virt")]
    platform: Platform,
    /// Build with the release profile instead of debug.
    #[arg(long)]
    release: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Platform {
    QemuVirt,
    #[value(name = "visionfive2")]
    VisionFive2,
}

impl Platform {
    fn as_str(self) -> &'static str {
        match self {
            Self::QemuVirt => "qemu-virt",
            Self::VisionFive2 => "visionfive2",
        }
    }
}

fn execute(command: &mut Command) -> Result<()> {
    eprintln!("> {command:?}");
    let status = command.status()?;
    if !status.success() {
        return Err(format!("command failed: {status}").into());
    }
    Ok(())
}

fn output(command: &mut Command) -> Result<String> {
    let result = command.output()?;
    if !result.status.success() {
        return Err(format!(
            "{command:?} failed: {}",
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(String::from_utf8(result.stdout)?.trim().to_owned())
}

fn objcopy() -> Result<PathBuf> {
    let rustc = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let sysroot = output(Command::new(&rustc).args(["--print", "sysroot"]))?;
    let version = output(Command::new(&rustc).arg("-vV"))?;
    let host = version
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .ok_or("rustc did not report its host triple")?;
    let path = Path::new(&sysroot)
        .join("lib/rustlib")
        .join(host)
        .join("bin")
        .join(format!("llvm-objcopy{}", env::consts::EXE_SUFFIX));
    if !path.is_file() {
        return Err(format!(
            "llvm-objcopy not found at {}; install the llvm-tools-preview toolchain component",
            path.display()
        )
        .into());
    }
    Ok(path)
}

fn build(root: &Path, options: &Options) -> Result<PathBuf> {
    // Fail before building if the artifact conversion tool is unavailable.
    let objcopy = objcopy()?;
    let profile = if options.release { "release" } else { "debug" };
    let target_dir = root.join("target").join(options.platform.as_str());
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command
        .current_dir(root)
        .args(["build", "--package", "oxide-core", "--target", TARGET])
        .arg("--target-dir")
        .arg(&target_dir)
        .env("OXIDE_PLATFORM", options.platform.as_str());
    if options.release {
        command.arg("--release");
    }
    execute(&mut command)?;

    let source = target_dir.join(TARGET).join(profile).join("oxide-core");
    let destination = root
        .join("dist")
        .join(options.platform.as_str())
        .join(profile);
    fs::create_dir_all(&destination)?;
    let elf = destination.join("oxide-kernel.elf");
    fs::copy(source, &elf)?;
    execute(
        Command::new(objcopy)
            .args(["-O", "binary"])
            .arg(&elf)
            .arg(destination.join("oxide-kernel.bin")),
    )?;
    eprintln!("Artifacts: {}", destination.display());
    Ok(elf)
}

fn main() {
    let cli = Cli::parse();
    if let Err(error) = cli.validate() {
        error.exit();
    }
    if let Err(error) = task(cli) {
        eprintln!("error: {error}");
        process::exit(1);
    }
}

fn task(cli: Cli) -> Result<()> {
    let (run, options) = match cli.command {
        Task::Build(options) => (false, options),
        Task::Run(options) => (true, options),
    };
    if options.platform == Platform::VisionFive2 {
        eprintln!(
            "WARNING: VisionFive 2 load address is provisional; verify firmware reservations before booting."
        );
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("xtask must be inside the workspace")?;
    let elf = build(root, &options)?;
    if run {
        execute(
            Command::new("qemu-system-riscv64")
                .args([
                    "-machine",
                    "virt",
                    "-nographic",
                    "-bios",
                    "default",
                    "-kernel",
                ])
                .arg(elf),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> std::result::Result<Cli, clap::Error> {
        let cli = Cli::try_parse_from(std::iter::once("xtask").chain(args.iter().copied()))?;
        cli.validate()?;
        Ok(cli)
    }

    #[test]
    fn defaults_to_qemu_debug() {
        let Task::Build(options) = parse(&["build"]).unwrap().command else {
            panic!("expected build command");
        };
        assert_eq!(
            options,
            Options {
                platform: Platform::QemuVirt,
                release: false
            }
        );
    }

    #[test]
    fn selects_board_and_profile() {
        let Task::Build(options) = parse(&["build", "--platform", "visionfive2", "--release"])
            .unwrap()
            .command
        else {
            panic!("expected build command");
        };
        assert_eq!(options.platform, Platform::VisionFive2);
        assert!(options.release);
        assert!(matches!(parse(&["run"]).unwrap().command, Task::Run(_)));
    }

    #[test]
    fn rejects_invalid_commands_and_unsupported_runs() {
        for args in [
            vec!["invalid"],
            vec!["build", "--platform"],
            vec!["build", "--platform", "unknown"],
            vec!["build", "--unknown"],
            vec!["run", "--platform", "visionfive2"],
        ] {
            assert!(parse(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn help_does_not_build() {
        for args in [vec!["--help"], vec!["build", "--help"], vec!["help", "run"]] {
            assert_eq!(parse(&args).unwrap_err().kind(), ErrorKind::DisplayHelp);
        }
        assert!(parse(&[]).is_err());
    }

    #[test]
    fn clap_configuration_is_valid() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }
}
