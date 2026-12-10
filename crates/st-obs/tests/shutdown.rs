use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

#[tokio::test]
async fn drop_session_closes_socket() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
        ws.send(Message::Text(
            r#"{"op":0,"d":{"authentication":null}}"#.into(),
        ))
        .await
        .unwrap();
        let _identify = ws.next().await;
        ws.send(Message::Text(r#"{"op":2,"d":{}}"#.into()))
            .await
            .unwrap();
        while let Some(msg) = ws.next().await {
            if msg.is_err() {
                break;
            }
        }
    });
    let cfg = st_core::ObsConfig {
        host: "127.0.0.1".into(),
        port: addr.port(),
        password: String::new(),
    };
    let session = st_obs::connect(&cfg).await.expect("connect");
    let client = session.client.clone();
    drop(session);
    let res = tokio::time::timeout(Duration::from_secs(3), server).await;
    assert!(res.is_ok(), "socket must close when the session is dropped");
    assert!(
        client.call("GetVersion", None).await.is_err(),
        "cloned client must be disconnected after the session is dropped"
    );
}
