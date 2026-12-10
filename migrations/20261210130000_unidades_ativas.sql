-- Rodada atual: somente as unidades com relatório na pasta "Relatórios VISA - 2" recebem link.
-- As demais continuam cadastradas (link desativado) e podem ser ativadas pelo painel da GAB.
-- Dados de identificação usados no documento final (resposta à VISA).

alter table units
    add column active      boolean not null default true,
    add column is_test     boolean not null default false,
    add column address     text    not null default '',
    add column coordinator text    not null default '',
    add column contact     text    not null default '';

update units set active = name in (
    'CSF Água Amarela',
    'CSF Bela Vista',
    'CSF Chico Mendes',
    'CSF Cristo Rei',
    'CSF Efapi',
    'CSF Esplanada',
    'CSF Jardim América',
    'CSF Jardim do Lago',
    'CSF Oeste',
    'CSF Paraíso/Leste',
    'CSF SAIC Centro Pediátrico',
    'CSF Santa Maria',
    'CSF Santo Antônio',
    'CSF São Pedro',
    'CSF Seminário',
    'CSF Sul',
    'CSF Vila Real'
);

-- Unidade fictícia para treinar e testar o fluxo completo; não entra nos totais do painel.
insert into units (name, is_test, address, coordinator, contact)
values ('Unidade de Teste', true, 'Rua de Teste, 100, Centro', 'Coordenadora de Teste', '(49) 0000-0000');
