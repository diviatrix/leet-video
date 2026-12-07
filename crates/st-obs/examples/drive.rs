// Отладочный инструмент: управление OBS через obs-websocket v5.
//
// Использование (пароль — из env ST_OBS_PASSWORD, хост/порт — ST_OBS_HOST/ST_OBS_PORT):
//   cargo run -p st-obs --example drive -- status
//   cargo run -p st-obs --example drive -- get <категория> <параметр>
//   cargo run -p st-obs --example drive -- set <категория> <параметр> <значение>
//   cargo run -p st-obs --example drive -- rec-start | rec-stop
//   cargo run -p st-obs --example drive -- events [секунды]

use st_core::ObsConfig;
use st_obs::{connect, ObsEvent};

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("status");

    let config = ObsConfig {
        host: std::env::var("ST_OBS_HOST").unwrap_or_else(|_| "localhost".into()),
        port: std::env::var("ST_OBS_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(4455),
        password: std::env::var("ST_OBS_PASSWORD").unwrap_or_default(),
    };

    let session = match connect(&config).await {
        Ok(session) => session,
        Err(e) => {
            eprintln!("нет соединения с OBS: {e}");
            std::process::exit(1);
        }
    };
    let client = session.client.clone();
    let mut events = session.events;

    match command {
        "status" => {
            println!("record: {:?}", client.get_record_status().await);
            println!("dir:    {:?}", client.get_record_directory().await);
        }
        "get" if args.len() == 3 => {
            let response = client
                .call(
                    "GetProfileParameter",
                    Some(serde_json::json!({
                        "parameterCategory": args[1],
                        "parameterName": args[2],
                    })),
                )
                .await;
            println!("{response:?}");
        }
        "set" if args.len() == 4 => {
            let response = client
                .call(
                    "SetProfileParameter",
                    Some(serde_json::json!({
                        "parameterCategory": args[1],
                        "parameterName": args[2],
                        "parameterValue": args[3],
                    })),
                )
                .await;
            println!("{response:?}");
        }
        "rec-start" => println!("{:?}", client.call("StartRecord", None).await),
        "rec-stop" => println!("{:?}", client.call("StopRecord", None).await),
        "raw" if args.len() >= 2 => {
            let data = args
                .get(2)
                .map(|s| serde_json::from_str(s).expect("JSON аргумента"));
            println!(
                "{:?}",
                client
                    .call(Box::leak(args[1].clone().into_boxed_str()), data)
                    .await
            );
        }
        "events" => {
            let seconds: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10);
            println!("слушаю события {seconds} с...");
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(seconds);
            loop {
                match tokio::time::timeout_at(deadline, events.recv()).await {
                    Ok(Some(event)) => {
                        let label = match &event {
                            ObsEvent::RecordStarted { path } => format!("RecordStarted {path:?}"),
                            ObsEvent::RecordStopped { path } => format!("RecordStopped {path:?}"),
                            ObsEvent::RecordFileChanged { path } => {
                                format!("RecordFileChanged {path:?}")
                            }
                            ObsEvent::StreamStarted => "StreamStarted".into(),
                            ObsEvent::StreamStopped => "StreamStopped".into(),
                        };
                        println!("[event] {label}");
                    }
                    Ok(None) => {
                        println!("OBS закрыл соединение");
                        break;
                    }
                    Err(_) => break, // время вышло
                }
            }
        }
        _ => {
            eprintln!("неизвестная команда: {args:?}");
            std::process::exit(2);
        }
    }
}
