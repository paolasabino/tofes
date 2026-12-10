-- PDF original do relatório da VISA, enviado ao cadastrar o relatório.
alter table reports add column source_pdf_key  text;
alter table reports add column source_pdf_name text;
