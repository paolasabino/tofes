# Deploy no Kubernetes

Tudo o que o sistema precisa roda num único namespace. Os arquivos ficam em
[`deploy/k8s/`](../deploy/k8s), e o Kustomize os aplica juntos.

| Arquivo | O que cria |
|---|---|
| `kustomization.yaml` | Namespace de destino, Secret gerado a partir de `secrets.env` e tag da imagem |
| `postgres.yaml` | Postgres 18 (StatefulSet + Service `postgres`, disco de 10 Gi) |
| `rustfs.yaml` | RustFS, o S3 dos anexos (StatefulSet + Service `rustfs`, disco de 20 Gi) |
| `app.yaml` | O tofes (ConfigMap, Deployment e Service `tofes`) |
| `ingress.yaml` | Domínio público com HTTPS e limite de upload de 64 MB |
| `secrets.env.example` | Modelo das senhas. A cópia preenchida, `secrets.env`, fica fora do git |

O app roda as migrações do banco e cria o bucket na inicialização. Não há
nenhum passo manual no banco.

## 1. Imagem

O GitHub Actions ([`.github/workflows/image.yml`](../.github/workflows/image.yml))
publica a imagem em `ghcr.io/paolasabino/tofes` a cada push. As tags são:

- `latest`, só para a `main`;
- o nome do branch, com `/` trocada por `-` (ex.: `feature-respostas-visa`);
- `sha-<commit completo>`, que é a tag recomendada para o deploy.

Por padrão, o pacote nasce **privado** no GitHub. Há duas saídas:

- Torná-lo público: GitHub → Packages → tofes → Package settings → Change visibility.
- Ou criar um secret de pull no namespace e descomentar `imagePullSecrets` em `app.yaml`:

  ```sh
  kubectl -n <namespace> create secret docker-registry ghcr \
    --docker-server=ghcr.io --docker-username=<usuario-github> \
    --docker-password=<token com read:packages>
  ```

Sem o GitHub, também dá para gerar a imagem numa máquina com Docker e enviá-la
ao registry do cluster:

```sh
docker build -t <registry>/tofes:<tag> .
docker push <registry>/tofes:<tag>
```

Nesse caso, troque `name`/`newName` e `newTag` em `images:` no `kustomization.yaml`.

## 2. Configurar

1. Em `deploy/k8s/kustomization.yaml`:
   - `namespace:` recebe o namespace do cluster;
   - `newTag:` recebe a tag da imagem (de preferência `sha-...`).
2. Crie as senhas:

   ```sh
   cp deploy/k8s/secrets.env.example deploy/k8s/secrets.env
   openssl rand -hex 24   # rode uma vez para cada senha
   ```

   Use só letras e números, porque as senhas entram em URLs de conexão. Na
   `RUSTFS_ACCESS_KEY`, use só maiúsculas e números.
3. Em `deploy/k8s/ingress.yaml`:
   - troque `tofes.exemplo.gov.br` pelo domínio (aparece em 2 lugares);
   - ajuste `ingressClassName` se o cluster não usar ingress-nginx;
   - descomente a linha do cert-manager se ele gerar os certificados.
4. Em `deploy/k8s/app.yaml`, troque `PUBLIC_URL` pelo mesmo domínio, com `https://`.
   Os links das unidades e setores são montados a partir dele.
5. Se o cluster não tiver StorageClass padrão, descomente `storageClassName` em
   `postgres.yaml` e `rustfs.yaml`.

## 3. Aplicar

```sh
kubectl create namespace <namespace>        # se ainda não existir
kubectl kustomize deploy/k8s | less         # revisar o que será criado
kubectl apply -k deploy/k8s
kubectl -n <namespace> rollout status statefulset/postgres
kubectl -n <namespace> rollout status statefulset/rustfs
kubectl -n <namespace> rollout status deployment/tofes
```

O pod do app espera o Postgres e o RustFS ficarem prontos (initContainer
`wait-deps`) antes de iniciar.

## 4. Conferir

```sh
kubectl -n <namespace> get pods,pvc,ingress
kubectl -n <namespace> logs deploy/tofes | grep "Painel da GAB"
kubectl -n <namespace> port-forward svc/tofes 8080:80   # e abra http://localhost:8080/healthz
```

- O log mostra o link do painel da GAB, que pede o login de `ADMIN_USER`/`ADMIN_PASSWORD`.
- `/healthz` deve responder `database: Ok` e `storage: Ok`.
- Os links das unidades aparecem no painel da GAB.

O banco do cluster começa vazio e gera links **novos**. Os links do ambiente
local não valem lá.

Console do RustFS (só interno):
`kubectl -n <namespace> port-forward svc/rustfs 9001`, depois abra
http://localhost:9001 e entre com as chaves do `secrets.env`.

## Atualizar

1. Faça push do código; o Actions publica `sha-<commit>`.
2. Troque `newTag` e rode `kubectl apply -k deploy/k8s` de novo.

A atualização é sem parada (`maxUnavailable: 0`). Se `secrets.env` mudar, o nome
do Secret muda junto e os pods reiniciam sozinhos.

## Backup

Os dados ficam nos dois PVCs: `data-postgres-0` e `data-rustfs-0`.

- Banco:

  ```sh
  kubectl -n <namespace> exec postgres-0 -- pg_dump -U tofes tofes > tofes.sql
  ```

- Anexos: qualquer cliente S3 (ex.: `aws s3 sync`) via port-forward da porta 9000.
