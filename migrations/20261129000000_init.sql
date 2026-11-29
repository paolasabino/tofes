-- Metadata for files kept in S3-compatible storage. The bytes live in the
-- bucket under `storage_key`; this table is the source of truth for what exists.
create table stored_files (
    id           uuid primary key default gen_random_uuid(),
    storage_key  text        not null unique,
    file_name    text        not null,
    content_type text        not null,
    size_bytes   bigint      not null check (size_bytes >= 0),
    created_at   timestamptz not null default now()
);
