# wdvx para PC

Reprodutor para Linux e Windows baseado no [Convx](https://github.com/cosmictaserdev-creator/Convx). Inclui busca no catálogo do YouTube Music, biblioteca local, fila e letras. A versão desktop ainda não tem todos os recursos do Android.

Arraste a janela pelo nome **wdvx** na barra lateral ou por uma área vazia da barra superior.

Sem conta do YouTube, use a estrela das músicas e dos álbuns para guardá-los no PC. As músicas aparecem em **Favourite Songs** e os álbuns em **Albums**. Em **All Playlists**, clique em **New playlist**; pelo menu de uma música, **Add to Playlist** também permite criar uma lista e adicionar a faixa de uma vez. Esses itens ficam no PC; reproduzir faixas do catálogo ainda requer internet, salvo quando baixadas.

### Álbuns das pastas de música

1. Em **Local Music**, clique em **Add music folder** e selecione uma pasta com músicas.
2. Em **Library → Albums**, clique em **New album**, selecione as faixas da pasta e salve.
3. Abra o álbum em **My albums** e clique em **Play** para ouvir offline.

Use **Edit album** para mudar o nome ou as faixas. **Delete album** remove só o álbum; os arquivos ficam no computador. Álbuns criados na versão anterior continuam disponíveis em **My albums**.

Em **Library → Artists**, você pode ver os artistas das músicas locais e baixadas sem entrar em uma conta. A lista acompanha as faixas que você baixa ou importa pelo aplicativo. Se copiar arquivos para uma pasta já adicionada, use **Local Music → Rescan** para indexá-los.

### Conversor de áudio

Em **Settings → Audio Converter**, escolha um ou mais arquivos locais e o formato de saída (MP3, WAV, FLAC ou M4A/AAC). Ao selecionar vários arquivos, escolha uma pasta para as cópias. Nomes em uso recebem um número; a conversão funciona offline e preserva os originais.

### Last.fm

Para registrar as reproduções automaticamente sem criar uma chave, instale o [Pano Scrobbler](https://kawaiidango.github.io/pano-scrobbler/) e autorize o Last.fm nele. No wdvx, entre em **Settings → Last.fm** e clique em **Share playback with Pano**. Toque uma faixa com título e artista e habilite o wdvx na lista de aplicativos do Pano. Mantenha o Pano aberto ou em segundo plano. A autorização no Last.fm aparece como Pano Scrobbler.

O compartilhamento fica desligado por padrão e disponibiliza a faixa aos aplicativos na sessão do sistema (MPRIS no Linux, SMTC no Windows). Desconecte a integração direta antes de usar o Pano para evitar duplicatas.

Para usar o wdvx como aplicativo autorizado diretamente, informe a chave e o segredo de uma aplicação registrada no Last.fm. Chaves novas [exigem Last.fm Pro](https://support.last.fm/t/api-update-pro-will-not-be-required-to-use-scrobbling-methods/121188). Clique em **Connect Last.fm**, aprove no navegador e volte para **Finish connection**. A conexão direta é guardada no armazenamento seguro do sistema; no Linux, isso exige `secret-tool` e um serviço de segredos ativo na sessão.

## Compilar

Use o JDK 21 e configure `ANDROID_HOME` com o Android SDK (plataforma 37) para os módulos compartilhados. Na raiz do repositório:

```sh
./gradlew -p clients/kmp :desktopApp:test :desktopApp:packageUberJarForCurrentOS
./gradlew -p clients/kmp :desktopApp:packageUberJarForCurrentOS -PdesktopTarget=windows-x64
```

No Windows, use `.\gradlew.bat` no lugar de `./gradlew`. Os JARs ficam em `clients/kmp/desktopApp/build/compose/jars/` e podem ser abertos com `java -jar <arquivo.jar>` na plataforma indicada no nome.

## Empacotar

Na plataforma de destino, use o `jpackage` do JDK 21. Copie o JAR da plataforma para `entrada/wdvx.jar` e extraia um JRE 21 completo da mesma plataforma para `jre/`. Use o `packageVersion` do Gradle em `--app-version`. O wdvx usa o executável Java do JRE para abrir o navegador de login em um processo separado.

```sh
jpackage --type app-image --name wdvx --app-version X.Y.Z --input entrada --main-jar wdvx.jar --runtime-image jre --icon app_icons/wdvx.png
```

No Windows, use `--icon app_icons/wdvx.ico`. O pacote portátil inclui o Java. Abra `wdvx.exe` no Windows ou `bin/wdvx` no Linux. No Linux, salvar o login exige `secret-tool` com um serviço de segredos ativo na sessão.

## Licença e créditos

O código e a identidade visual do wdvx seguem a [GPL-3.0](../../../LICENSE). Os créditos ao Convx original e os avisos de terceiros estão em [NOTICE](../../../NOTICE). Ao distribuir o pacote, inclua ambos os arquivos e disponibilize o código-fonte correspondente.
