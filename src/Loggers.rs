use log::LevelFilter;
use log4rs::append::file::FileAppender;
use log4rs::config::{Appender, Config, Root};
use log4rs::encode::pattern::PatternEncoder;

pub fn log_n_exit(s: String) -> ! {
    log::error!("{}", s);
    std::process::exit(1)
}

pub fn initialize() {
    let logfile = FileAppender::builder()
        .encoder(Box::new(PatternEncoder::new(
            "[{d(%Y-%m-%d %H:%M:%S)}]{l} - {m}\n",
        )))
        .build("log/output.log")
        .expect("Error creating file appender");

    let env_log_level = std::env!("LOG_LEVEL");
    let &filter_level;
    println!("{:?}", env_log_level);
    if env_log_level == "DEBUG" {
        filter_level = LevelFilter::Debug;
    } else if env_log_level == "ERROR" {
        filter_level = LevelFilter::Error;
    } else if env_log_level == "OFF" {
        filter_level = LevelFilter::Off;
    } else if env_log_level == "WARN" {
        filter_level = LevelFilter::Warn;
    } else if env_log_level == "TRACE" {
        filter_level = LevelFilter::Trace;
    } else {
        filter_level = LevelFilter::Info;
    }

    let root_builder = Root::builder().appender("logfile").build(filter_level);

    let config = Config::builder()
        .appender(Appender::builder().build("logfile", Box::new(logfile)))
        .build(root_builder)
        .expect("Error creating config builder");

    log4rs::init_config(config).expect("Error initializing logger");
    log::info!("Logger initialized");
}
