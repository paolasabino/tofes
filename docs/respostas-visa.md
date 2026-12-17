# Respostas aos Relatórios da VISA

Sistema para as unidades de saúde responderem, item por item, aos relatórios de vistoria
da Vigilância Sanitária, com continuidade de resposta pelos setores.

## Quem acessa e como

Unidades e setores não têm login: cada um recebe um **link próprio** (`/a/<código>`). O
código decide o que a pessoa vê. O **painel da GAB** pede, além do link, **login e senha**
(janela do próprio navegador), definidos no servidor pelas variáveis `ADMIN_USER` e
`ADMIN_PASSWORD`. Sem essas variáveis o painel fica bloqueado. O navegador guarda o login
até ser fechado; para sair, feche todas as janelas do navegador.

| Link de           | Vê                                   | Pode                                                         |
| ----------------- | ------------------------------------ | ------------------------------------------------------------ |
| Unidade (CSF/CEO) | Só os relatórios da própria unidade  | Cadastrar e editar itens, responder, anexar, acionar setores, finalizar |
| Setor             | Itens em que foi marcado + todos os relatórios | Responder (marcado ou não), anexar, acionar outro setor |
| GAB (nível central) | Painel com tudo                    | Tudo o que a unidade faz, mais reabrir/excluir relatórios, gerar novos links |

- O link da GAB aparece no log ao iniciar o app (`Painel da GAB: …`) e o painel lista os
  links de todas as unidades e setores para copiar e enviar.
- Só as unidades da rodada atual (as 17 da pasta "Relatórios VISA - 2") têm link ativo. As
  demais continuam cadastradas, com o link desligado, em "Unidades fora desta rodada";
  o botão **Ativar** religa o link.
- A **Unidade de Teste** serve para treinar o fluxo completo. Ela não entra nos totais do
  painel; ao terminar, exclua o relatório de teste.
- Se um link vazar, use **Gerar novo link** no painel: o antigo deixa de funcionar.

## Fluxo

1. **Cadastro do relatório** (GAB ou a própria unidade): anexar o PDF recebido da VISA.
   O sistema lê o PDF e separa os itens numerados (A = encontrado, B = adequação
   solicitada), as recomendações do consultório odontológico e os documentos a encaminhar,
   e lê a data da vistoria e os fiscais. Quando o relatório tem uma segunda tabela (ex.:
   "TÉRREO"), os itens dela ficam numerados "TÉRREO 1", "TÉRREO 2"... Itens podem ser
   corrigidos, incluídos ou excluídos depois.
   - A unidade é identificada pelo PDF ("RELATÓRIO CSF SUL"); se a escolhida for outra, o
     cadastro é recusado para o relatório não ir para a unidade errada. A Unidade de Teste
     aceita o PDF de qualquer unidade.
   - O PDF original fica guardado e aparece no topo do relatório ("Relatório da VISA").
   - PDF digitalizado (imagem do papel) não tem texto para ler: o sistema avisa, e o
     relatório pode ser cadastrado colando o texto ("Sem o PDF? Cole o texto do
     relatório") ou incluindo os itens um a um.
2. **Resposta da unidade**, item por item. Obrigatórios: resposta, responsável, situação
   (C – Concluído, EA – Em andamento, P – Pendente), data e nome de quem responde. A data
   depende da situação: **Concluído em** dd/mm/aaaa (C) ou **Solicitado em** dd/mm/aaaa
   (EA/P); não pode ser depois de hoje. Anexos são opcionais (fotos, memorandos, laudos)
   em PDF, Word (.doc/.docx), PNG ou JPEG.
3. **Acionar setor**: com situação EA ou P, aparecem os setores para marcar, inclusive a
   GAB. O setor vê o item em "Itens aguardando a sua resposta" (a GAB, no topo do painel,
   em "Itens aguardando a resposta da GAB") e responde **abaixo** da resposta da unidade.
   Nenhuma resposta substitui outra: cada uma fica registrada com autor, data e cor do setor.
   Itens concluídos (C) não acionam setor.
4. **Nível central**: a GAB e os setores podem responder qualquer item, mesmo sem marcação.
   - **Editar resposta**: depois de enviada, a resposta pode ser corrigida por quem a enviou
     (o mesmo link: a unidade, ou o setor) e pela GAB. Todos os campos podem mudar, inclusive
     os setores acionados e os anexos (remover os enviados, acrescentar novos); as regras
     de preenchimento são as mesmas da resposta nova. A resposta passa a mostrar "editada
     em dd/mm/aaaa hh:mm". Desmarcar um setor que ainda não respondeu retira a demanda
     dele; marcar um novo setor o aciona. Com o relatório finalizado, só a GAB edita as
     respostas da unidade.
5. **Finalizar**: quando todos os itens têm resposta, a unidade (ou a GAB) finaliza. Depois
   disso a unidade não altera mais; a GAB pode reabrir.

6. **Documento final (PDF)**: no relatório, o botão **Documento final (PDF)** abre a resposta
   à VISA no mesmo modelo das respostas já enviadas: identificação da unidade, plano de
   ação item por item (com as respostas dos setores como continuidade), recomendações do
   consultório odontológico, documentos solicitados e relação de anexos com as fotos.
   Clique em **Salvar em PDF / Imprimir** e escolha "Salvar como PDF". Endereço,
   coordenador(a) e contato da unidade são preenchidos uma vez nessa mesma tela. Anexos
   que não são imagem (PDF de memorandos, laudos) aparecem listados para envio junto.

Um item conta como respondido quando tem resposta da unidade ou da GAB.

## Cores

| Setor                                      | Cor           |
| ------------------------------------------ | ------------- |
| Patrimônio                                 | laranja       |
| Infraestrutura                             | verde         |
| Gerência da Assistência Farmacêutica (GAF) | azul claro    |
| Almoxarifado                               | azul escuro   |
| Gerência de Saúde Bucal (GSB)              | amarelo       |
| Gerência da Atenção Básica (GAB)           | rosa          |
| Unidade                                    | cinza-azulado |

## Para colocar em uso

Hoje o app roda só neste computador (`127.0.0.1`). Para as unidades e setores acessarem,
ele precisa estar num servidor (ou na rede da Secretaria) e a variável `PUBLIC_URL` deve
apontar para o endereço público, para que os links do painel saiam corretos.
