//! What an AI app gets.

#[path = "../../core/tests/common/mod.rs"]
mod common;

use std::{
    net::{Ipv4Addr, TcpListener},
    sync::Arc,
};

use bytescape_core::{app::App, model::Event};
use bytescape_mcp::{Tools, message, serve_http};
use common::{Fixture, TestApp};
use rmcp::{RoleClient, ServiceExt, model::CallToolRequestParams, service::RunningService};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

const FILES: &[(&str, usize)] = &[("big/movie.mov", 90_000), ("notes.txt", 5000)];

/// An agent connected to the tools, the way a real one is.
struct Agent(RunningService<RoleClient, ()>);

impl Agent {
    async fn of(app: Arc<App>) -> Self {
        let (ours, theirs) = tokio::io::duplex(1024 * 1024);
        tokio::spawn(async move { Tools::new(app).serve(ours).await.unwrap().waiting().await });
        Self(().serve(theirs).await.unwrap())
    }

    /// The answer, or why there is none.
    async fn call(&self, tool: &'static str, arguments: Value) -> Result<Value, String> {
        let arguments = arguments.as_object().unwrap().clone();
        let request = CallToolRequestParams::new(tool).with_arguments(arguments);
        let result = self.0.call_tool(request).await.map_err(|error| error.to_string())?;
        let text = result.content[0].as_text().unwrap().text.clone();
        if result.is_error == Some(true) { Err(text) } else { Ok(serde_json::from_str(&text).unwrap()) }
    }
}

fn allowed_app(fixture: &Fixture) -> Arc<App> {
    let test = fixture.start();
    test.scan_home();
    test.app.allow_agents();
    test.app
}

#[tokio::test(flavor = "multi_thread")]
async fn every_tool_answers() {
    let fixture = Fixture::new(FILES);
    let agent = Agent::of(allowed_app(&fixture)).await;
    let tools = agent.0.list_all_tools().await.unwrap();
    let names: Vec<_> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(names.len(), 9);
    assert!(tools.iter().all(|tool| tool.description.is_some()));
    for name in [
        "list_scans",
        "get_scan",
        "list_folder",
        "search_scan",
        "largest_files",
        "file_types",
        "cleanup_suggestions",
        "duplicate_files",
    ] {
        assert!(names.contains(&name) && message("http://x", "key", true).contains(name), "{name}");
        agent.call(name, json!({ "query": "movie" })).await.unwrap();
    }
    assert!(message("http://x", "key", true).contains("move_to_trash"));
    assert!(!message("http://x", "key", false).contains("move_to_trash"), "not offered while it is off");

    assert_eq!(agent.call("get_scan", json!({})).await.unwrap()["files"], 2);
    let folder = agent.call("list_folder", json!({ "path": fixture.path("big"), "limit": 1 })).await.unwrap();
    assert_eq!(folder["children"][0]["path"], json!(fixture.path("big/movie.mov")));
    for (category, count) in [("videos", 1), ("all", 2)] {
        let files = agent.call("largest_files", json!({ "type": category })).await.unwrap();
        assert_eq!(files["matchingFiles"], count, "{category}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn deletes_only_after_a_yes_in_the_window() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    test.scan_home();
    test.app.allow_agents();
    let agent = Agent::of(test.app.clone()).await;
    let wanted = json!({ "paths": [fixture.path("big/movie.mov")] });
    let off = agent.call("move_to_trash", wanted.clone()).await.unwrap_err();
    assert!(off.contains("turned off") && off.contains("another way"), "{off}");

    test.app.let_agents_trash(true);
    let answer = async |yes: bool| {
        let known = requests(&test);
        let (reply, ()) = tokio::join!(agent.call("move_to_trash", wanted.clone()), async {
            while requests(&test).len() == known.len() {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
            assert!(fixture.path("big/movie.mov").exists(), "still there while the user reads");
            test.app.answer_trash(requests(&test).last().unwrap(), yes);
        });
        reply
    };
    assert!(answer(false).await.unwrap_err().contains("said no"));
    assert!(fixture.path("big/movie.mov").exists());
    let reply = answer(true).await.unwrap();
    assert_eq!(reply["status"], "in Trash");
    assert!(reply["bytes"].as_u64().unwrap() >= 90_000);
    assert!(!fixture.path("big/movie.mov").exists());
    assert_eq!(agent.call("get_scan", json!({})).await.unwrap()["files"], 1);
}

fn requests(test: &TestApp) -> Vec<String> {
    let asked = test.events().into_iter().filter_map(|event| match event {
        Event::TrashAsked { request } => Some(request.id),
        _ => None,
    });
    asked.collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn off_until_the_user_turns_it_on() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    let agent = Agent::of(test.app.clone()).await;
    assert!(agent.call("list_scans", json!({})).await.unwrap_err().contains("turned off"));
    test.app.allow_agents();
    assert_eq!(agent.call("list_scans", json!({})).await, Ok(json!({ "scans": [] })));

    let key = test.app.agent_key().unwrap();
    let saved = std::fs::read_to_string(fixture.setup().settings).unwrap_or_default();
    assert!(!saved.contains(&key), "never written down");
    drop(test);
    assert_eq!(fixture.start().app.agent_key(), None, "closing the app ends access");
}

#[tokio::test(flavor = "multi_thread")]
async fn mistakes_are_explained() {
    let fixture = Fixture::new(FILES);
    let agent = Agent::of(allowed_app(&fixture)).await;
    let unknown = agent.call("get_scan", json!({ "scanId": "../../etc" })).await;
    assert_eq!(unknown, Err("Scan not found".to_owned()));
    let folder = agent.call("list_folder", json!({ "path": "/nowhere" })).await;
    assert!(folder.unwrap_err().contains("/nowhere"));
    assert!(agent.call("search_scan", json!({})).await.is_err(), "no query");
    assert!(agent.call("list_folder", json!({ "limit": "many" })).await.is_err());
    assert!(agent.call("delete_everything", json!({})).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn http_answers_programs_here_and_no_web_page() {
    let fixture = Fixture::new(FILES);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let app = allowed_app(&fixture);
    tokio::spawn(serve_http(listener, app.clone()));
    let key = app.agent_key().unwrap();
    assert!(message("http://x", &key, false).contains(&key));

    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "get_scan", "arguments": {} } });
    let send = async |headers: &str| {
        let key = app.agent_key().unwrap_or_default();
        let (body, mut stream) = (body.to_string(), TcpStream::connect(address).await.unwrap());
        let length = body.len();
        let request = format!(
            "POST /mcp HTTP/1.1\r\n{headers}authorization: Bearer {key}\r\naccept: application/json, text/event-stream\r\nconnection: close\r\ncontent-length: {length}\r\n\r\n{body}"
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        (reply.split(' ').nth(1).unwrap().parse::<u16>().unwrap(), reply)
    };
    const JSON: &str = "content-type: application/json\r\n";
    let (status, reply) = send(&format!("host: {address}\r\n{JSON}")).await;
    assert_eq!(status, 200, "{reply}");
    assert!(reply.contains("\\\"files\\\": 2"), "{reply}");
    assert_eq!(send(&format!("host: localhost\r\norigin: http://localhost:3000\r\n{JSON}")).await.0, 200);
    for refused in [
        "host: evil.example\r\n",
        "host: localhost.evil.example\r\n",
        "host: 127.0.0.1\r\norigin: https://evil.example\r\n",
        "host: 127.0.0.1\r\norigin: null\r\n",
    ] {
        assert_eq!(send(&format!("{refused}{JSON}")).await.0, 403, "{refused}");
    }
    assert_eq!(send("host: 127.0.0.1\r\ncontent-type: text/plain\r\n").await.0, 415);
}

#[tokio::test(flavor = "multi_thread")]
async fn http_wants_the_key_of_right_now() {
    let fixture = Fixture::new(FILES);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let app = allowed_app(&fixture);
    let old = app.agent_key().unwrap();
    tokio::spawn(serve_http(listener, app.clone()));
    // One connection for all of it, as a real AI app may keep.
    let mut stream = TcpStream::connect(address).await.unwrap();
    let mut status = async |header: &str| {
        let request = format!("GET /mcp HTTP/1.1\r\nhost: {address}\r\n{header}\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut reply = [0; 4096];
        let length = stream.read(&mut reply).await.unwrap();
        String::from_utf8_lossy(&reply[..length]).split(' ').nth(1).unwrap().to_owned()
    };
    let bearer = |key: &str| format!("authorization: Bearer {key}\r\n");
    assert_ne!(status(&bearer(&old)).await, "401");
    for wrong in [String::new(), bearer(""), bearer("nope"), format!("authorization: {old}\r\n")] {
        assert_eq!(status(&wrong).await, "401", "{wrong}");
    }

    app.allow_agents();
    assert_eq!(app.agent_key().as_ref(), Some(&old), "copying the message again keeps the key");
    app.stop_agents();
    for off in [String::new(), bearer(""), bearer(&old)] {
        assert_eq!(status(&off).await, "401", "{off}");
    }
    app.allow_agents();
    assert_eq!(status(&bearer(&old)).await, "401");
    assert_ne!(status(&bearer(&app.agent_key().unwrap())).await, "401");
}
