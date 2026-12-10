-- Respostas aos relatórios de vistoria da Vigilância Sanitária (VISA).
--
-- Cada unidade (CSF) e cada setor acessa o sistema por um link secreto (access_token).
-- Um relatório pertence a uma unidade e tem itens (exigências, recomendações
-- odontológicas e documentos solicitados). Cada item recebe uma sequência de
-- respostas: da unidade, dos setores acionados e do nível central (GAB). Uma resposta
-- nunca altera outra; elas se acumulam como continuidade.

drop table if exists stored_files;

create table units (
    id           uuid primary key default gen_random_uuid(),
    name         text not null unique,
    access_token text not null unique default replace(gen_random_uuid()::text, '-', ''),
    created_at   timestamptz not null default now()
);

create table sectors (
    code         text primary key,
    name         text not null,
    short_name   text not null,
    color        text not null,
    -- Nível central (GAB): vê o painel, cadastra relatórios e unidades.
    is_central   boolean not null default false,
    position     int not null,
    access_token text not null unique default replace(gen_random_uuid()::text, '-', '')
);

insert into sectors (code, name, short_name, color, is_central, position) values
    ('gab',            'Gerência da Atenção Básica',           'GAB',            '#d63384', true,  0),
    ('patrimonio',     'Patrimônio',                           'Patrimônio',     '#f07c00', false, 1),
    ('infraestrutura', 'Infraestrutura',                       'Infraestrutura', '#2f9e44', false, 2),
    ('gaf',            'Gerência da Assistência Farmacêutica', 'GAF',            '#4dabf7', false, 3),
    ('almoxarifado',   'Almoxarifado',                         'Almoxarifado',   '#1c3d8c', false, 4),
    ('gsb',            'Gerência de Saúde Bucal',              'GSB',            '#f2c200', false, 5);

insert into units (name) values
    ('CEO'),
    ('CSF Água Amarela'),
    ('CSF Alto da Serra'),
    ('CSF Bela Vista'),
    ('CSF Belvedere'),
    ('CSF Chico Mendes'),
    ('CSF Colônia Cella'),
    ('CSF Cristo Rei'),
    ('CSF Efapi'),
    ('CSF Eldorado'),
    ('CSF Esplanada'),
    ('CSF Goio-En'),
    ('CSF Jardim América'),
    ('CSF Jardim do Lago'),
    ('CSF Marechal Bormann'),
    ('CSF Norte'),
    ('CSF Oeste'),
    ('CSF Paraíso/Leste'),
    ('CSF Quedas do Palmital'),
    ('CSF SAIC Centro Pediátrico'),
    ('CSF Santa Maria'),
    ('CSF Santo Antônio'),
    ('CSF São Pedro'),
    ('CSF Sede Figueira'),
    ('CSF Seminário'),
    ('CSF Sul'),
    ('CSF Vila Real');

create table reports (
    id              uuid primary key default gen_random_uuid(),
    unit_id         uuid not null references units(id) on delete cascade,
    title           text not null,
    inspection_date date,
    due_date        date,
    memo            text not null default '',
    inspectors      text not null default '',
    -- Preenchido quando a unidade finaliza o envio das respostas.
    submitted_at    timestamptz,
    created_at      timestamptz not null default now()
);
create index reports_unit_idx on reports(unit_id);

create table items (
    id          uuid primary key default gen_random_uuid(),
    report_id   uuid not null references reports(id) on delete cascade,
    kind        text not null check (kind in ('exigencia', 'odontologia', 'documento')),
    number      text not null,
    -- A) não conformidade encontrada / recomendação / documento
    finding     text not null,
    -- B) adequação solicitada
    requirement text not null default '',
    position    int not null,
    created_at  timestamptz not null default now()
);
create index items_report_idx on items(report_id);

create table responses (
    id             uuid primary key default gen_random_uuid(),
    item_id        uuid not null references items(id) on delete cascade,
    author_unit_id uuid references units(id) on delete cascade,
    author_sector  text references sectors(code),
    author_name    text not null,
    body           text not null,
    responsible    text not null default '',
    deadline       text not null default '',
    status         text not null check (status in ('C', 'EA', 'P')),
    -- Setores acionados por esta resposta.
    marked_sectors text[] not null default '{}',
    created_at     timestamptz not null default now(),
    check ((author_unit_id is null) <> (author_sector is null))
);
create index responses_item_idx on responses(item_id);

create table attachments (
    id           uuid primary key default gen_random_uuid(),
    response_id  uuid not null references responses(id) on delete cascade,
    storage_key  text not null unique,
    file_name    text not null,
    content_type text not null,
    size_bytes   bigint not null check (size_bytes >= 0),
    created_at   timestamptz not null default now()
);
create index attachments_response_idx on attachments(response_id);

-- Marcação de um setor em um item: pendente até o setor responder.
create table sector_requests (
    id          uuid primary key default gen_random_uuid(),
    item_id     uuid not null references items(id) on delete cascade,
    sector      text not null references sectors(code),
    created_at  timestamptz not null default now(),
    answered_at timestamptz,
    unique (item_id, sector)
);
create index sector_requests_sector_idx on sector_requests(sector);
