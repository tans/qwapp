use std::{path::PathBuf, time::Duration};

use anyhow::{anyhow, Context};
use reqwest::{multipart, Client};
use serde_json::Value;
use tauri::async_runtime;
use tokio::fs;
use tokio::time;
use url::Url;

const FILE_DIR: &str = r"C:\botfiles";

pub struct UploadService {
    client: Client,
    upload_url: Url,
    origin: String,
    file_dir: PathBuf,
}

impl UploadService {
    pub fn start(hook_url: Url) {
        match Self::new(hook_url) {
            Ok(service) => {
                async_runtime::spawn(async move {
                    service.run().await;
                });
            }
            Err(err) => {
                eprintln!("上传守护启动失败: {err}");
            }
        }
    }

    fn new(hook_url: Url) -> anyhow::Result<Self> {
        let client = Client::builder()
            .build()
            .context("create upload HTTP client")?;

        let mut upload_url = hook_url.clone();
        upload_url.set_path("/api/upload");
        upload_url.set_query(hook_url.query());

        let origin = format!(
            "{}://{}",
            hook_url.scheme(),
            hook_url.host_str().unwrap_or_default()
        );

        let file_dir = PathBuf::from(FILE_DIR);
        std::fs::create_dir_all(&file_dir).context("create upload files directory")?;

        Ok(Self {
            client,
            upload_url,
            origin,
            file_dir,
        })
    }

    async fn run(self) {
        let mut ticker = time::interval(Duration::from_secs(5));
        ticker.tick().await;
        loop {
            if let Err(err) = self.upload_once().await {
                eprintln!("上传守护发生错误: {err}");
            }
            ticker.tick().await;
        }
    }

    async fn upload_once(&self) -> anyhow::Result<()> {
        let resp = self
            .client
            .get(self.upload_url.clone())
            .send()
            .await
            .context("请求上传预注册接口失败")?;

        if !resp.status().is_success() {
            return Err(anyhow!("上传预注册接口返回 {}", resp.status()));
        }

        let body: Value = resp.json().await.context("解析上传预注册返回值失败")?;

        let md5 = body
            .pointer("/img/md5")
            .or_else(|| body.pointer("/file/md5"))
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("上传返回值缺少 md5"))?;

        let file_path = self.file_dir.join(md5);
        if fs::metadata(&file_path).await.is_err() {
            return Ok(());
        }

        let bytes = fs::read(&file_path).await.context("读取待上传文件失败")?;

        let part = multipart::Part::bytes(bytes)
            .file_name(md5.to_string())
            .mime_str("application/octet-stream")
            .context("构造 multipart 文件字段失败")?;

        let form = multipart::Form::new()
            .part("file", part)
            .text("md5", md5.to_string())
            .text("save_path", file_path.to_string_lossy().to_string());

        let post = self
            .client
            .post(self.upload_url.clone())
            .multipart(form)
            .header("origin", &self.origin)
            .send()
            .await
            .context("上传文件失败")?;

        if !post.status().is_success() {
            return Err(anyhow!("上传文件接口返回 {}", post.status()));
        }

        Ok(())
    }
}
