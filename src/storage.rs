//! File storage over the S3 protocol. Works with AWS S3 and any S3-compatible
//! service (SeaweedFS locally, Cloudflare R2, Backblaze B2, Garage, Ceph, ...).

use aws_sdk_s3::{
    Client,
    config::{Builder, Credentials, Region, RequestChecksumCalculation, ResponseChecksumValidation},
    primitives::ByteStream,
};
use std::time::Duration;

use crate::config::S3Config;

#[derive(Clone)]
pub struct Storage {
    client: Client,
    bucket: String,
}

impl Storage {
    pub async fn new(cfg: &S3Config) -> Self {
        let creds = Credentials::new(
            &cfg.access_key_id,
            &cfg.secret_access_key,
            None,
            None,
            "tofes-env",
        );
        let mut builder = Builder::new()
            .behavior_version_latest()
            .region(Region::new(cfg.region.clone()))
            .credentials_provider(creds)
            .force_path_style(cfg.force_path_style)
            // Only send/verify checksums when the operation requires them; many
            // S3-compatible stores do not support the newer default checksums.
            .request_checksum_calculation(RequestChecksumCalculation::WhenRequired)
            .response_checksum_validation(ResponseChecksumValidation::WhenRequired);
        if let Some(endpoint) = &cfg.endpoint {
            builder = builder.endpoint_url(endpoint);
        }
        Self {
            client: Client::from_conf(builder.build()),
            bucket: cfg.bucket.clone(),
        }
    }

    pub fn bucket(&self) -> &str {
        &self.bucket
    }

    /// Creates the bucket if it does not exist yet, retrying while the service starts.
    pub async fn ensure_bucket(&self) {
        for attempt in 1..=15 {
            if self.client.head_bucket().bucket(&self.bucket).send().await.is_ok() {
                tracing::info!("storage bucket `{}` is ready", self.bucket);
                return;
            }
            match self.client.create_bucket().bucket(&self.bucket).send().await {
                Ok(_) => {
                    tracing::info!("created storage bucket `{}`", self.bucket);
                    return;
                }
                Err(e) => {
                    tracing::warn!("storage not ready (attempt {attempt}): {e}");
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
        tracing::error!("storage bucket `{}` is not available; continuing without it", self.bucket);
    }

    pub async fn status(&self) -> Result<String, String> {
        self.client
            .head_bucket()
            .bucket(&self.bucket)
            .send()
            .await
            .map(|_| format!("bucket `{}` reachable", self.bucket))
            .map_err(|e| format!("{e:?}"))
    }

    pub async fn put(
        &self,
        key: &str,
        body: Vec<u8>,
        content_type: &str,
    ) -> Result<(), aws_sdk_s3::Error> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .content_type(content_type)
            .body(ByteStream::from(body))
            .send()
            .await?;
        Ok(())
    }

    pub async fn get(&self, key: &str) -> Result<Vec<u8>, anyhow::Error> {
        let out = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await?;
        Ok(out.body.collect().await?.into_bytes().to_vec())
    }

    pub async fn delete(&self, key: &str) -> Result<(), aws_sdk_s3::Error> {
        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await?;
        Ok(())
    }
}
