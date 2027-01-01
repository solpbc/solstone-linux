linux.about.ageday = { $count ->
    [one] há { $formatted } dia
    [many] há { $formatted } de dias
   *[other] há { $formatted } dias
}

linux.about.agehour = { $count ->
    [one] há { $formatted } hora
    [many] há { $formatted } de horas
   *[other] há { $formatted } horas
}

linux.about.ageminute = { $count ->
    [one] há { $formatted } minuto
    [many] há { $formatted } de minutos
   *[other] há { $formatted } minutos
}

linux.about.app = app para linux

linux.about.block = { $app }{ $break }{ $journal }

linux.about.journal = diário

linux.about.lastseen = { $journal } · visto pela última vez { $age }

linux.about.now = agora há pouco

linux.about.unknown = versão do diário desconhecida

linux.about.version = { $name } { $version }

linux.about.versionarch = { $name } { $version } · { $arch }

linux.about.versionbuild = { $name } { $version } ({ $build })

linux.about.versionbuildarch = { $name } { $version } ({ $build }) · { $arch }

linux.about.versionbuildos = { $name } { $version } ({ $build }) · { $os }

linux.about.versionbuildosarch = { $name } { $version } ({ $build }) · { $os } · { $arch }

linux.about.versionbuildosversion = { $name } { $version } ({ $build }) · { $os } { $osversion }

linux.about.versionbuildosversionarch = { $name } { $version } ({ $build }) · { $os } { $osversion } · { $arch }

linux.about.versionos = { $name } { $version } · { $os }

linux.about.versionosarch = { $name } { $version } · { $os } · { $arch }

linux.about.versionosversion = { $name } { $version } · { $os } { $osversion }

linux.about.versionosversionarch = { $name } { $version } · { $os } { $osversion } · { $arch }

linux.addmore.browseall = ver todos os importadores no seu diário

linux.addmore.browsealldesc = diários, blogs, conversas de IA, notas e corpo

linux.addmore.checkingstatusnote = verificando o estado…

linux.addmore.choosefiles = escolher arquivos neste computador

linux.addmore.choosefilesdesc = PDFs, áudio, imagens ou uma exportação de app

linux.addmore.devicesunavailable = não foi possível carregar quais dos seus outros dispositivos usam estas fontes agora.

linux.addmore.empty = nada correspondeu a "{ $query }".

linux.addmore.guide = guia

linux.addmore.includesfamily = inclui { $member }

linux.addmore.loadingnote = verificando seu diário…

linux.addmore.localbrowsersdesc = páginas em sites que você permite nos seus navegadores

linux.addmore.localclaudecodedesc = o que você digitou no Claude Code, a resposta anterior e a última resposta de cada sessão

linux.addmore.localcodexdesc = o que você digitou no Codex, a resposta anterior e a última resposta de cada sessão

linux.addmore.localfoldersdesc = notas, documentos e imagens das pastas escolhidas

linux.addmore.localobsidiandesc = notas em Markdown de um cofre local

linux.addmore.localscreendesc = sua tela e a atividade da área de trabalho

linux.addmore.localscreenshotsdesc = capturas de tela salvas neste computador

linux.addmore.localterminaldesc = sessões do tmux neste computador

linux.addmore.needsjournal = precisa de um diário

linux.addmore.offlinenote = não foi possível conectar ao seu diário agora. as fontes neste computador e as importações de arquivos continuam funcionando.

linux.addmore.openfailed = não foi possível abrir seu diário agora. tente novamente.

linux.addmore.openimports = abrir as importações no seu diário

linux.addmore.opensources = abrir as fontes no seu diário

linux.addmore.refusednote = seu diário parou de aceitar este computador. pareie de novo para ver as fontes que se conectam a ele, os importadores de apps e as fontes dos seus outros dispositivos.

linux.addmore.searcharia = buscar fontes, apps e importações

linux.addmore.searchplaceholder = buscar fontes, apps ou exportações

linux.addmore.sectionimports = importar arquivos ou de outro app

linux.addmore.sectionlocal = neste computador

linux.addmore.sectionlocalactive = já ativas

linux.addmore.sectionotherdevices = disponíveis nos seus outros dispositivos

linux.addmore.sectionsyncs = conectar ao seu diário

linux.addmore.servicedownnote = o app solstone não está em execução ou não está respondendo agora.

linux.addmore.setup = configurar

linux.addmore.unpairednote = conecte um diário para ver as fontes que se conectam a ele, os importadores de apps e as fontes dos seus outros dispositivos.

linux.addmore.unsupportednote = atualize seu diário para ver aqui as fontes e os importadores do diário.

linux.addmore.usedon = usada em { $devices }

linux.agents.automationwarning = use isto só para sessões em que quem digita é você. evite se outra ferramenta conduz ou encapsula { $agent } aqui, porque uma entrada automática parece igual à sua.

linux.agents.checking = verificando sessões…

linux.agents.checkingdetail = verificando suas sessões de { $agent }…

linux.agents.choicehelper = com "manter ativado", o histórico que você já tem vai para o seu diário e a fonte permanece ativada para sessões novas. com "importar uma vez", você importa o histórico que já tem uma única vez e ela permanece desativada.

linux.agents.claudecodebreath = o app solstone recebe o que você digitou no Claude Code, junto com a resposta anterior, e a última resposta de cada sessão depois que a sessão fica 30 minutos sem atividade. tudo vai para o seu diário. a saída das ferramentas e as sessões não interativas ou de SDK ficam de fora. prompts mais antigos do que as transcrições que o Claude Code guarda chegam sem respostas.

linux.agents.cli.about = gerenciar as fontes de sessão do Claude Code e do Codex

linux.agents.cli.busyline = trabalhando nas sessões de { $agent }…

linux.agents.cli.helpwarning = use isto só para sessões em que quem digita é você. evite se outra ferramenta conduz ou encapsula o Claude Code ou o Codex aqui, porque a entrada automatizada parece igual à sua.

linux.agents.cli.nonefound = nenhum registro de sessão do Claude Code ou do Codex encontrado nos lugares de sempre.

linux.agents.cli.notdetected = nenhum registro de sessão de { $agent } encontrado no lugar de sempre.

linux.agents.cli.offabout = desativar uma fonte de agente de programação

linux.agents.cli.onabout = ativar uma fonte de agente de programação (inclui o histórico que já existe)

linux.agents.cli.onceabout = importar uma vez o histórico que já existe, sem ativar a fonte

linux.agents.cli.oncestarted = importando seu histórico de { $agent } uma vez. { $agent } permanece desativado quando termina.

linux.agents.cli.statusabout = mostrar as fontes de agente de programação detectadas e o estado delas

linux.agents.cli.statusline = { $agent }: { $state }

linux.agents.cli.turnedoff = { $agent } está desativado. o que já está no seu diário permanece.

linux.agents.cli.turnedon = { $agent } está ativado, inclusive o histórico que você já tem.

linux.agents.cli.warning = nota: use isto só para sessões em que quem digita é você. evite se outra ferramenta conduz ou encapsula { $agent } aqui, porque a entrada automatizada parece igual à sua.

linux.agents.codexbreath = o app solstone recebe o que você digitou no Codex, junto com a resposta anterior, e a última resposta de cada sessão depois que a sessão fica 30 minutos sem atividade. tudo vai para o seu diário. a saída das ferramentas e as sessões não interativas ou de SDK ficam de fora.

linux.agents.importing = importando o histórico…

linux.agents.importingdetail = importando seu histórico de { $agent }…

linux.agents.importonce = importar uma vez

linux.agents.keepon = manter ativado

linux.agents.paused = em pausa enquanto o app solstone está em pausa.

linux.agents.staysinjournal = o que já está no seu diário permanece se você desativar isto.

linux.agents.trouble = problema com as sessões do { $agent }. verifique se os registros de sessão do { $agent } podem ser lidos e se o seu diário está acessível e atualizado, e tente novamente.

linux.agents.troublesub = não foi possível concluir

linux.agents.turnoff = desativar

linux.agents.waiting = { $count ->
    [one] { $display } aguardando sincronizar
    [many] { $display } aguardando sincronizar
   *[other] { $display } aguardando sincronizar
}

linux.bin.solstoneterminal.couldnotinstallsiginthandler = não foi possível instalar o manipulador de { $literal1 }: { $err }

linux.bin.solstoneterminal.couldnotinstallsigtermhandler = não foi possível instalar o manipulador de { $literal1 }: { $err }

linux.bin.solstoneterminal.executablemustbeabsolute = { $value1 }: o executável precisa ser absoluto

linux.bin.solstoneterminal.nothinghere = { $value1 }: nada aqui

linux.bin.solstoneterminal.stillrunning = { $value1 }: ainda em execução

linux.browser.status.browserconnected = navegador: { $value1 } conectado

linux.browser.status.browserpagesthiscomputerwaiting = { $ws1 }{ $value1 } de páginas do navegador neste computador, aguardando ir para o seu diário

linux.browser.status.chromeedge = Chrome ou Edge

linux.browser.status.ifyouhaventyet = { $ws1 }se ainda não adicionou, adicione a extensão solstone ao { $served }: { $url }

linux.browser.status.n0kb = { $value1 } KB

linux.browser.status.n1mb = { $value1 } MB

linux.cli.agreewithoutbeingasked = concordar sem perguntar

linux.cli.anothercopyofthesolstoneappisalreadyrunning = Outra cópia do app solstone já está em execução neste login, então esta não iniciou. Pare a outra cópia e tente novamente.

linux.cli.browserendpointisnottrusted = o endpoint do navegador não é confiável

linux.cli.cachex = cache:{ $ws1 }{ $value1 }

linux.cli.cachexnotcreatedyet = cache:{ $ws1 }{ $value1 } (ainda não criado)

linux.cli.commandoutputexceededitsbound = a saída do comando passou do limite

linux.cli.commandtimedout = tempo limite do comando esgotado

linux.cli.configupdateerrorx = erro ao atualizar a configuração: { $error }

linux.cli.configx = configuração: { $value1 }

linux.cli.confirmyourjournalsmarkexitcodes0pairedand = confirme a marca do seu diário.{ $ws1 }Códigos de saída:{ $ws2 }0{ $ws3 }pareado e confirmado, ou já confirmado{ $ws4 }1{ $ws5 }não pareado, nada mudou, ou sem terminal{ $ws6 }2{ $ws7 }erro de uso{ $ws8 }5{ $ws9 }retido

linux.cli.couldnotdiscardthebrowserpagesx = não foi possível descartar as páginas do navegador: { $error }

linux.cli.couldnotstartx = não foi possível iniciar: { $error }

linux.cli.couldntkeepthatlinkforthe = não foi possível manter esse link para a janela: { $error }

linux.cli.credentialabsent = credencial ausente

linux.cli.discardfailed = falha no descarte

linux.cli.discardreplytoolarge = resposta de descarte grande demais

linux.cli.discardwaitingbrowserpages = descartar as páginas do navegador que aguardam

linux.cli.drawcursor = Desenhar cursor

linux.cli.editsettings = editar configurações

linux.cli.enterapositiveinteger = Digite um inteiro positivo.

linux.cli.enteryorn = Digite { $literal1 } ou { $literal2 }.

linux.cli.erroreditingsettingsx = Erro ao editar as configurações: { $error }

linux.cli.errorx = Erro: { $error }

linux.cli.howmanyminutestopausefordefaultuntilyouresu = Por quantos minutos pausar (padrão: até você retomar)

linux.cli.installgnomeandkwinactivityhelperassets = instalar os recursos do auxiliar de atividade de { $command1 } e { $command2 }

linux.cli.installsystemduserservice = Instalar o serviço de usuário do systemd

linux.cli.invaliddiscardreply = resposta de descarte inválida

linux.cli.journalversionx = versão do diário: { $version-str }

linux.cli.linkedprivatestateisalreadyinuse = O estado privado vinculado já está em uso

linux.cli.missingexecutabledirectory = diretório do executável ausente

linux.cli.moveexistingsolstonetmuxinto = transferir para este app um solstone for { $command0 } que já existe

linux.cli.nosessionbussothereisnodesktoptosetupx = sem barramento de sessão, então não há área de trabalho para configurar: { $error }

linux.cli.notset = (não definido)

linux.cli.pairthisdevicewithyourjournal = parear este dispositivo com seu diário

linux.cli.pairthisdevicewithyourjournalexitcodes0pair = parear este dispositivo com seu diário.{ $ws1 }Códigos de saída:{ $ws2 }0{ $ws3 }pareado e confirmado, ou já confirmado{ $ws4 }1{ $ws5 }não pareado, nada mudou, ou sem terminal{ $ws6 }2{ $ws7 }erro de uso{ $ws8 }5{ $ws9 }retido

linux.cli.pauseintake = pausar a recepção

linux.cli.resumeintake = retomar a recepção

linux.cli.screenaudiodesktopactivityoff = tela, áudio e atividade da área de trabalho: on ou off

linux.cli.segmentdurationinsecondsdefault300 = Duração do segmento em segundos (padrão: 300)

linux.cli.segmentintervalseconds = Intervalo do segmento em segundos

linux.cli.servicex = { $ws1 }serviço: { $value1 }

linux.cli.settingsboolprompt = { $label } [{ $answer }]:{ $ws1 }

linux.cli.settingsintprompt = { $label } [{ $current }]:{ $ws1 }

linux.cli.settingssavedtox = { $ws1 }Configurações salvas em { $value1 }

linux.cli.setupappalreadyrunning = a configuração inicial não pôde começar porque o app solstone está em execução. pare o app solstone primeiro e tente novamente. nenhuma entrada foi consumida; o estado do app, a configuração e o estado privado não mudaram.

linux.cli.setupconfigfailed = a configuração inicial falhou antes do pareamento porque o app solstone não pôde atualizar a própria configuração com segurança.

linux.cli.setupconnectionfailed = a configuração inicial falhou: o app solstone não pôde conectar ao seu diário.

linux.cli.setupfailedx = a configuração inicial falhou: { $error }

linux.cli.setupthegnomepaneliconwherepauseandresumel = configurar o ícone de painel do { $command1 }, onde ficam pausar e retomar

linux.cli.showstatus = mostrar estado

linux.cli.showwhetherterminaliswhat = mostrar se o terminal está ativado e o que está fazendo

linux.cli.showyourappandjournalversions = mostrar as versões do app e do diário

linux.cli.startatlogin = iniciar o app solstone ao entrar: on ou off

linux.cli.startatloginnotinstalled = o app solstone ainda não está configurado para executar neste computador. { $literal1 } inicia o app agora e quando você entrar.

linux.cli.startpaused = Iniciar em pausa

linux.cli.startupcouldnotcontinuebecausethesolstoneapp = A inicialização não pôde continuar porque o app solstone não pôde limpar o estado de sincronização da execução anterior. Verifique se o app solstone pode gravar os dados locais e tente novamente.

linux.cli.startupcouldnotcontinuebecausethesolstoneapp2 = A inicialização não pôde continuar porque o app solstone não pôde preparar os dados locais com segurança. Verifique se o app solstone pode gravar os dados locais e tente novamente.

linux.cli.streamnamedefaultstohostnamederived = Nome do fluxo (padrão: derivado do nome do host)

linux.cli.streamx = fluxo: { $stream }

linux.cli.terminaloffstatus = terminal: { $command3 } ou status

linux.cli.thesetakeeffectthenexttimethesolstoneappsta = Passam a valer na próxima vez que o app solstone iniciar.

linux.cli.thesolstoneappforlinuxtakesinwhatyousharew = o app solstone para linux recebe o que você compartilha com ele, e tudo vai para o seu diário. parte do solstone.

linux.cli.turnterminal = ativar o terminal

linux.cli.turnterminaloff = desativar o terminal

linux.cli.uninstallsystemduserservice = Desinstalar o serviço de usuário do systemd

linux.cli.verifyinstallprerequisites = Verificar os pré-requisitos da instalação

linux.cli.windowscopeexitedx = o escopo da janela encerrou: { $status }

linux.clipboard.agentinstructions = app solstone para linux (repositório: { $repo })
    Origem: { $repository }
    Leia INSTALL.md em { $install } para a configuração e a arquitetura.
    Configuração: { $config_path }
    Segmentos: { $captures_dir }
    Registros: { $logs }
    Serviço: { $service }

linux.control.screenandaudioneedyourdesktopsession = tela e áudio: precisam da sua sessão de área de trabalho, e nenhuma está em execução

linux.control.solstonefortmuxhadbeenstoppedso = { $ws1 }o solstone for { $literal2 } tinha sido parado, então o terminal permanece desativado

linux.control.terminalhistorycontinued = { $ws1 }histórico do terminal: continuado

linux.control.terminalhistorycontinuedundertheoldpairing = { $ws1 }histórico do terminal: continuado, no pareamento antigo

linux.control.thesolstoneappdidnotanswerin = o app solstone não respondeu a tempo; tente novamente daqui a pouco.

linux.control.thesolstoneappisntrunning = { $ws1 }o app solstone não está em execução

linux.control.thesolstoneappisntrunningstart = o app solstone não está em execução; inicie-o e tente novamente.

linux.control.thesolstoneappisstartingtryagain = o app solstone está iniciando; tente novamente daqui a pouco

linux.control.thisneedsattentionpleasecontactsupport = { $ws1 }isto precisa de atenção: por favor, fale com o suporte

linux.copy.aboutheading = sobre o solstone

linux.copy.aboutmadeby = feito por { $literal1 }.

linux.copy.activityonly = só atividade

linux.copy.activityroute = rota de atividade

linux.copy.anythingwaitingsyncstaysthis = o que aguarda sincronizar permanece neste computador. para ver o que fazer, execute: { $literal1 }

linux.copy.anythingwaitingtosyncstaysonthiscomputerthe = o que aguarda sincronizar permanece neste computador. o app solstone vai tentar de novo quando o seu diário estiver acessível.

linux.copy.appsleftoutofdesktopactivity = aplicativos deixados de fora da atividade da área de trabalho

linux.copy.appversion = versão do app

linux.copy.attentioncount = { $count ->
    [one] { $formatted } precisa de atenção
    [many] { $formatted } precisam de atenção
   *[other] { $formatted } precisam de atenção
}

linux.copy.audio = áudio

linux.copy.audiointakecancontinue = a recepção de áudio pode continuar.

linux.copy.availablelogsareshownbelowcheckthenotesforg = os registros disponíveis aparecem abaixo. verifique as notas em busca de intervalos em falta antes de salvar uma cópia.

linux.copy.cancelpairing = cancelar o pareamento

linux.copy.checkingstatus = verificando o estado…

linux.copy.checkstatus = verificar o estado

linux.copy.choose = escolher

linux.copy.choosefolder = escolher uma pasta

linux.copy.choosefolder.v4cba918b = escolher uma pasta…

linux.copy.chooseobsidianvault = escolher o seu cofre { $literal1 }

linux.copy.configfile = arquivo de configuração

linux.copy.confirming = confirmando…

linux.copy.confirmyourjournalsmark = confirmar a marca do seu diário

linux.copy.connected = conectado a

linux.copy.connecting = conectando…

linux.copy.connectjournal = conectar ao seu diário

linux.copy.copysaved = cópia salva.

linux.copy.couldntcheckwhetherallyoursettingsweresaved = não foi possível verificar se todas as suas configurações foram salvas. leia-as de novo antes de tentar novamente.

linux.copy.couldntcheckwhetherintakepausedcheckstatusbe = não foi possível verificar se a recepção pausou. verifique o estado antes de tentar novamente.

linux.copy.couldntcheckwhetherintakeresumedcheckstatusb = não foi possível verificar se a recepção foi retomada. verifique o estado antes de tentar novamente.

linux.copy.couldntcheckwhetherpairingfinishedcheckstatus = não foi possível verificar se o pareamento terminou. verifique o estado antes de tentar novamente.

linux.copy.couldntopenthatlinkvisitsupportsolstoneappo = não foi possível abrir esse link. visite { $literal1 } ou envie um e-mail para { $literal2 }.

linux.copy.couldntopenthesolstonewindow = não foi possível abrir a janela do solstone

linux.copy.couldntopenthesolstonewindowopenxfordetails = não foi possível abrir a janela do solstone. abra { $path } para ver os detalhes.

linux.copy.couldntopenyourbrowsertryagainoropenyourjo = não foi possível abrir o seu navegador. tente novamente ou abra o seu diário pelo endereço de sempre.

linux.copy.couldntpauseintaketryagain = não foi possível pausar a recepção. tente novamente.

linux.copy.couldntreadthelogfilestryagain = não foi possível ler os arquivos de registro. tente novamente.

linux.copy.couldntreadthelogstryagain = não foi possível ler os registros. tente novamente.

linux.copy.couldntreadthesolstoneappsstatuscheckwhethe = não foi possível ler o estado do app solstone. verifique se ele está em execução e tente novamente.

linux.copy.couldntreadyoursettingstryagainbeforemaking = não foi possível ler as suas configurações. tente novamente antes de fazer alterações.

linux.copy.couldntrestartthesolstoneappcheckthedetails = não foi possível reiniciar o app solstone. verifique os detalhes e tente novamente.

linux.copy.couldntresumeintaketryagain = não foi possível retomar a recepção. tente novamente.

linux.copy.couldntsaveactivityintaketryagain = não foi possível salvar a recepção de atividade. tente novamente.

linux.copy.couldntsaveallyoursettingsyoureditsarestill = não foi possível salvar todas as suas configurações. as suas edições continuam aqui. tente novamente.

linux.copy.couldntsavethecopytrysavingtoanotherfolder = não foi possível salvar a cópia. tente salvar em outra pasta.

linux.copy.couldntsaveyouranswertryagain = não foi possível salvar a sua resposta. tente novamente.

linux.copy.couldntsaveyoursettingscheckthedetailsthent = não foi possível salvar as suas configurações. verifique os detalhes e tente novamente.

linux.copy.couldntstartthesolstoneappcheckthedetailsth = não foi possível iniciar o app solstone. verifique os detalhes e tente novamente.

linux.copy.couldntverify = não foi possível verificar

linux.copy.couldntverifyjournalso = não foi possível verificar o seu diário, então nada se conectou. tente novamente ou cole um link de pareamento.

linux.copy.couldntworkoutthismarksotheresnothingtoco = não foi possível determinar esta marca, então não há o que comparar. o pareamento atual continua em uso.

linux.copy.couldntworkoutyourjournalsmarksotheresnot = não foi possível determinar a marca desse diário, então não há o que comparar. obtenha um novo link de pareamento do seu diário e tente novamente.

linux.copy.countwaitingsync = { $count } aguardando sincronizar

linux.copy.d1 = enquanto isto está ativado, o app solstone recebe as capturas de tela que você tira neste computador, e o seu diário guarda cada uma no minuto em que você a tirou.

linux.copy.d10 = algumas ferramentas de captura salvam só quando você pede, e uma captura de tela que não foi salva não entra.

linux.copy.d15 = mais sobre isto

linux.copy.d8 = não foi possível encontrar uma pasta Screenshots neste computador. escolha a pasta em que as suas capturas de tela são salvas.

linux.copy.d8pickertitle = escolher a pasta em que as suas capturas de tela são salvas

linux.copy.desktopactivity = atividade da área de trabalho

linux.copy.desktopactivityisonwheneverthesolstoneapptak = a atividade da área de trabalho fica ativada sempre que o app solstone recebe a sua tela, e pausar pausa as duas. o app solstone recebe o app, o título da janela, os endereços web e o tempo ativo ou inativo que você compartilha com ele, e tudo vai para o seu diário.

linux.copy.doesthismatchyourjournal = corresponde ao seu diário?

linux.copy.drawcursor = desenhar cursor

linux.copy.enterawholenumbergreaterthan0 = digite um número inteiro maior que 0.

linux.copy.foundjournalthiscomputer = o seu diário foi encontrado neste computador

linux.copy.from = de { $folder }

linux.copy.getafreshlink = obter um link novo

linux.copy.gethelp = obter ajuda

linux.copy.healthdetails = detalhes do estado do sistema

linux.copy.heldinvitechecking = verificando…

linux.copy.heldinvitediscard = descartar o convite

linux.copy.heldinviteneedsupdatebody = este convite precisa de uma versão mais nova do seu diário que aceite o compartilhamento. o convite permanece salvo neste dispositivo, então não é preciso reenviá-lo. quando o seu diário estiver atualizado, tente novamente.

linux.copy.heldinviteneedsupdatetitle = o seu diário ainda não pode abrir este convite

linux.copy.heldinvitenotreadybody = o seu diário ainda está sendo configurado ou restaurado. o convite permanece salvo neste dispositivo, então não é preciso reenviá-lo. termine no seu diário e tente novamente.

linux.copy.heldinvitenotreadytitle = o seu diário ainda não está pronto

linux.copy.heldinvitestillneedsupdate = verificado agora há pouco. o seu diário ainda não pode abrir este convite.

linux.copy.heldinvitestillnotready = verificado agora há pouco. o seu diário ainda está sendo configurado ou restaurado.

linux.copy.heldinviteunreachable = não foi possível verificar o seu diário agora. o convite continua salvo neste dispositivo. tente novamente daqui a pouco.

linux.copy.help = ajuda

linux.copy.helpreport = relatar um problema

linux.copy.intake = recepção

linux.copy.intakeisntrunning = a recepção não está em execução.

linux.copy.intakeispauseduntilyouresume = a recepção está em pausa até você retomar.

linux.copy.intakeisrunning = a recepção está em execução.

linux.copy.journal = diário

linux.copy.journal3 = seu diário

linux.copy.journaldetails = detalhes do diário

linux.copy.journallinkinvalidbody = copie o link completo da sua conversa e abra-o de novo.

linux.copy.journallinkinvalidtitle = este link de diário não é válido.

linux.copy.journalneedsupdatebeforeit = o seu diário precisa de uma atualização antes de poder receber estas notas. elas aguardam neste computador.

linux.copy.journalsetupaction = configurar um diário neste computador

linux.copy.journalsetupfailed = não foi possível preparar o seu diário. execute { $literal1 } em um terminal para ver o que precisa de atenção.

linux.copy.journalsetupinbrowser = termine a configuração inicial no seu navegador.

linux.copy.journalsetupinstall = instalar o diário

linux.copy.journalsetupnotinstalled = o diário ainda não está instalado neste computador.

linux.copy.journalsetupopenfailed = o seu diário está preparado, mas o navegador não abriu. execute { $literal1 } em um terminal para terminar a configuração inicial.

linux.copy.journalsetuppreparing = preparando o seu diário…

linux.copy.keepdesktopactivityonwhilepaused = manter a atividade da área de trabalho ativada durante a pausa

linux.copy.lastchecked = última verificação

linux.copy.lastdelivery = última entrega

linux.copy.lastdeliveryvalue = última entrega: { $value }

linux.copy.linuxdoesnotclassifyprivatewindows = o linux não classifica janelas privadas.

linux.copy.mark = marca

linux.copy.markunavailable = marca indisponível

linux.copy.moveit = mover

linux.copy.movesolstonetmux = transferir para cá o solstone for { $literal1 }?

linux.copy.needahandreachahumanwerehappytohelp = precisa de ajuda? fale com a gente. ajudamos com prazer.

linux.copy.needattention = precisam de atenção

linux.copy.needsattention = precisa de atenção

linux.copy.newpairingcancelled = novo pareamento cancelado

linux.copy.newpairingcancelledyourcurrentpairingstaysin = novo pareamento cancelado. o pareamento atual continua em uso.

linux.copy.nologfilesareavailableyettryagainafterusing = ainda não há arquivos de registro. tente novamente depois de usar o app.

linux.copy.norecentlogsareavailableyettryagainafterusi = ainda não há registros recentes. tente novamente depois de usar o app.

linux.copy.notpresented = não · apresentada

linux.copy.nothingthiscomputerhaskept = nada do que este computador guardou foi para esse diário por este link. você pode ter colado o link errado, ou algo não está certo. obtenha um novo link de pareamento do seu diário e tente novamente, ou envie um e-mail para { $literal1 } e vamos ajudar.

linux.copy.nothingwaitinggoesintoyourjournaluntilyoudo = nada do que aguarda vai para o seu diário até você fazer isso.

linux.copy.noticealerts = notificações neste computador

linux.copy.noticealertsoff = desativadas. ative isto para receber banners da área de trabalho pela sua sessão de área de trabalho.

linux.copy.noticealertson = ativadas. notificações novas aparecem como banners da área de trabalho.

linux.copy.noticeapionly = o histórico de notificações ainda não está pronto no seu diário. atualize o seu diário para abri-lo aqui.

linux.copy.noticedenied = este computador não pode abrir o histórico de notificações.

linux.copy.noticeheadless = instalações pela linha de comando, sem área de trabalho, não mostram banners. em vez disso, abra o histórico de notificações no seu diário.

linux.copy.noticehistory = histórico de notificações

linux.copy.noticehistorybody = abra as notificações salvas no seu diário.

linux.copy.noticehistoryopen = abrir o histórico de notificações

linux.copy.noticelocked = desbloqueie o seu diário e tente o histórico de notificações de novo.

linux.copy.noticeportal = algumas áreas de trabalho do linux não abrem o app quando você clica em um banner. se o clique não fizer nada, abra o histórico de notificações aqui.

linux.copy.noticesection = notificações

linux.copy.noticeunavailable = nenhum serviço de notificação da área de trabalho respondeu nesta sessão. o histórico de notificações continua funcionando aqui.

linux.copy.noticeunsupported = o seu diário ainda não tem histórico de notificações.

linux.copy.notpaired = não pareado

linux.copy.notreachingyourjournalrightnow = o seu diário não está acessível agora

linux.copy.notthisdevice = não está neste dispositivo

linux.copy.notyet = ainda não

linux.copy.obsidian = { $literal1 }

linux.copy.obsidianwarning = o seu diário já tem um cofre chamado { $vault } de outro dispositivo. se você continuar, as alterações dos dois dispositivos vão para o seu diário.

linux.copy.obsidianwarningdate = o seu diário já tem um cofre chamado { $vault } de outro dispositivo, atualizado pela última vez em { $date }. se você continuar, as alterações dos dois dispositivos vão para o seu diário.

linux.copy.obsidianwarningdevice = o seu diário já tem um cofre chamado { $vault } de { $device }. se você continuar, as alterações dos dois dispositivos vão para o seu diário.

linux.copy.obsidianwarningdevicedate = o seu diário já tem um cofre chamado { $vault } de { $device }, atualizado pela última vez em { $date }. se você continuar, as alterações dos dois dispositivos vão para o seu diário.

linux.copy.off = desativado

linux.copy.offmeansnonethreegoes = desativado significa que nenhum dos três vai para o seu diário, seja o que for que a sua área de trabalho esteja fazendo.

linux.copy.ofinyourjournal = { $done } de { $total } no seu diário

linux.copy.omittedbytes = { $count ->
    [one] { $break }[omitido { $formatted } byte]{ $break }
    [many] { $break }[omitidos { $formatted } de bytes]{ $break }
   *[other] { $break }[omitidos { $formatted } bytes]{ $break }
}

linux.copy.on = ativado

linux.copy.openthenetworkappinyourjournalandgetapairi = abra a página de rede no seu diário e obtenha um link de pareamento.

linux.copy.openyourjournal = abrir seu diário

linux.copy.otherfilesinstaywheretheyare = os outros arquivos em { $folder } permanecem onde estão.

linux.copy.pairadevice = parear um dispositivo

linux.copy.pairagain = parear de novo

linux.copy.pairing = pareando…

linux.copy.pairingcancelledgetafreshpairinglinkfromyour = pareamento cancelado. obtenha um novo link de pareamento do seu diário quando quiser.

linux.copy.pairingdidntgothroughgetanewpairinglinkfro = o pareamento não foi adiante. obtenha um novo link de pareamento do seu diário e tente novamente.

linux.copy.pairinglink = link de pareamento

linux.copy.partthisvaultcant = parte deste cofre não pode ser lida. verifique as permissões das pastas dentro dele. o restante do cofre continua indo para o seu diário.

linux.copy.pasteapairinglinkfromyourjournal = cole um link de pareamento do seu diário.

linux.copy.pastepairinglink = cole o link de pareamento

linux.copy.pause = pausar

linux.copy.paused = em pausa

linux.copy.pausing = pausando…

linux.copy.quit = encerrar o solstone

linux.copy.quitfailed = não foi possível parar o app solstone. tente novamente.

linux.copy.readinglogs = lendo os registros…

linux.copy.readrecentlogs = ler os registros recentes

linux.copy.readsettingsagain = ler as configurações de novo

linux.copy.readthelogsbelowthenchoosewhethertosaveaco = leia os registros abaixo e escolha se quer salvar uma cópia.

linux.copy.readthesolstoneappsrecentlogsbeforesavinga = leia os registros recentes do app solstone antes de salvar uma cópia para um relato de suporte. nada é enviado daqui.

linux.copy.recentlogs = registros recentes

linux.copy.restarting = reiniciando…

linux.copy.restartneeded = reinício necessário

linux.copy.restartthesolstoneapp = reiniciar o app solstone

linux.copy.resume = retomar

linux.copy.resuming = retomando…

linux.copy.s1 = capturas de tela

linux.copy.s10counting = verificando…

linux.copy.s10today = começar a partir de hoje

linux.copy.s11 = escolha até onde voltar e depois importe-as.

linux.copy.s12 = não foi possível contar as suas capturas de tela.

linux.copy.s14 = uma captura de tela que já está no seu diário permanece lá se você a excluir da pasta.

linux.copy.s15 = o que já está no seu diário permanece quando você pausa ou desativa isto.

linux.copy.s16computer = capturas de tela que você tira enquanto isto está em pausa não entram.

linux.copy.s17 = as capturas de tela que já estão no seu diário não são importadas de novo.

linux.copy.s19 = aguardando ir para o seu diário

linux.copy.s21 = aguardando uma atualização do diário. as suas capturas de tela aguardam neste computador.

linux.copy.s22 = pasta

linux.copy.s23 = só entra o que o app solstone consegue identificar como captura de tela.

linux.copy.s7 = de antes de hoje

linux.copy.s9 = você vai ver quantas capturas de tela há antes de qualquer uma entrar.

linux.copy.saveacopy = salvar uma cópia…

linux.copy.savesettings = salvar configurações

linux.copy.saving = salvando…

linux.copy.savingcopy = salvando a cópia…

linux.copy.savingwritesexactlythepreviewabove = salvar grava exatamente a prévia acima.

linux.copy.screen = tela

linux.copy.screenandaudioarepauseduntilyouresumedesktop = a tela e o áudio ficam em pausa até você retomar. a atividade da área de trabalho continua.

linux.copy.screenandaudiostillpausedesktopactivitykeeps = se você ativar isto, pausar interrompe a tela e o áudio, mas mantém a atividade da área de trabalho ativada.

linux.copy.screenaudiodesktopactivity = tela, áudio e atividade da área de trabalho

linux.copy.screenintakeiswaiting = a recepção de tela está aguardando

linux.copy.screenshotslookback76 = os últimos 30 dias

linux.copy.screenshotslookback77 = os últimos 6 meses

linux.copy.screenshotslookback78 = o último ano

linux.copy.screenshotslookback79 = tudo

linux.copy.screenshotslookback80 = nada de antes de hoje

linux.copy.seconds = segundos

linux.copy.segmentinterval = intervalo do segmento

linux.copy.settings = configurações

linux.copy.settingsactivityonlyhelp = só atividade da área de trabalho, com a tela e o som desativados.

linux.copy.settingssaved = configurações salvas.

linux.copy.solstoneappcantread = o app solstone não consegue ler este cofre. verifique se a pasta dele está lá e se o disco em que ele fica está conectado. nada muda no seu diário enquanto ele está fora de alcance.

linux.copy.solstoneappcouldntsave = o app solstone não conseguiu salvar o ponto em que parou neste cofre. verifique se este computador tem espaço livre.

linux.copy.solstoneappdidntfind = o app solstone não encontrou um cofre neste computador. escolha a pasta dele.

linux.copy.solstoneapptakesnotesone = o app solstone recebe as notas de um cofre neste computador. todas vão para o seu diário, e depois cada uma conforme muda. o seu cofre permanece como está.

linux.copy.somenotescouldntgo = algumas notas não puderam ir para o seu diário. o app solstone tenta de novo na próxima vez que iniciar.

linux.copy.somethingansweredinsteadjournal = algo respondeu no lugar do seu diário

linux.copy.somethingansweredthiscomputerat = algo respondeu a este computador em { $address }, e não é o diário com o qual este computador está pareado. pode ser outro dispositivo usando esse endereço agora, ou o seu diário, se a identidade dele foi redefinida. se a marca sob "o que respondeu" for a mesma que o seu diário mostra agora, pareie este computador de novo.

linux.copy.somethingansweredthiscomputerthrough = algo respondeu a este computador pela retransmissão, e não é o diário com o qual este computador está pareado. isto é menos certo do que uma conexão direta.

linux.copy.starting = iniciando…

linux.copy.startpaused = iniciar em pausa

linux.copy.startthesolstoneapp = iniciar o app solstone

linux.copy.statusunavailable = estado indisponível

linux.copy.syncingjournal = sincronizando com o seu diário…

linux.copy.takestmuxsessionsallit = recebe as suas sessões de { $literal1 }, e tudo vai para o seu diário. precisa de { $literal1 } neste computador, e funciona via { $literal2 } e sem área de trabalho.

linux.copy.terminal = terminal

linux.copy.thatdoesntmatch = não corresponde

linux.copy.thatfolderisntobsidian = essa pasta não é um cofre { $literal1 }, então o app solstone não a adicionou. escolha a pasta do próprio cofre.

linux.copy.thatfoldersnamecan = o nome dessa pasta não pode ser o nome de um cofre no seu diário. renomeie a pasta e tente novamente.

linux.copy.thatpairinglinkisntonethesolstoneappcanrea = esse link de pareamento não é um que o app solstone consiga ler. obtenha um novo link de pareamento do seu diário e tente novamente.

linux.copy.thefolderisntonthiscomputer = a pasta { $folder } não está mais neste computador.

linux.copy.thelogpreviewwaslimitedmorelogtextmaybeava = { $ws1 }[a prévia do registro foi limitada; pode haver mais texto de registro]{ $ws1 }

linux.copy.thepairingchangedwhileyouwerecheckingitsmark = o pareamento mudou enquanto você verificava a marca dele. verifique a marca atual antes de confirmar.

linux.copy.thepairingwindowclosedgetanewpairinglinkfro = o tempo para parear acabou. pegue um link de pareamento novo no seu diário e tente novamente.

linux.copy.thesetakeeffectthenexttimethesolstoneappsta = alterações em "só atividade" passam a valer na próxima vez que o app solstone iniciar.

linux.copy.thesolstoneappcannowconnecttoyourjournal = o app solstone agora pode se conectar ao seu diário.

linux.copy.thesolstoneapphasntansweredyetcheckforades = o app solstone ainda não respondeu. procure um pedido de compartilhamento da área de trabalho e verifique o estado.

linux.copy.thesolstoneapprestartedwithyoursavedsettings = o app solstone reiniciou com as suas configurações salvas.

linux.copy.thewindowcouldntstartopenxfordetails = a janela não pôde iniciar. abra { $path } para ver os detalhes.

linux.copy.thewindowcouldntstarttryopeningitagain = a janela não pôde iniciar. tente abri-la de novo.

linux.copy.thewindowneedsgtk46ornewercouldntloadits = a janela precisa do { $literal1 } 4.6 ou mais novo. não foi possível carregar as bibliotecas de área de trabalho dela. abra { $path } para ver os detalhes.

linux.copy.thisisjournal = este é o seu diário

linux.copy.thismovessolstonetmuxinto = isto move para este app o solstone for { $literal1 }, e ele para de vez. o que ainda aguarda vai para o seu diário por este app, e o que não pode ir permanece neste computador. se este app ainda não está pareado, ele pareia com o diário que o solstone for { $literal1 } usa.

linux.copy.thisstartsthesolstoneappnow = isto inicia o app solstone agora. abrir só esta janela não inicia a recepção.

linux.copy.thisstartsthesolstoneappnowandatsigninopen = isto inicia o app solstone agora e ao entrar. abrir só esta janela não inicia a recepção.

linux.copy.toolargebring = grande demais para importar

linux.copy.tryagain = tentar novamente

linux.copy.turningthisoffstopsbringing = desativar isto interrompe a importação de alterações. o que já está no seu diário continua lá, e o que aguarda continua neste computador até você ativar de novo.

linux.copy.turnoff = desativar

linux.copy.unavailable = indisponível

linux.copy.updateshow = com as atualizações automáticas ativadas, o app atualiza junto com o seu diário quando o instalador do solstone configurou os dois neste computador. caso contrário, execute o instalador do solstone de novo com --upgrade.

linux.copy.updatesjournalversion = versão do diário

linux.copy.usethisvault = usar este cofre

linux.copy.vault = cofre

linux.copy.vaultsthiscomputer = cofres neste computador

linux.copy.vaultwiththisnameis = um cofre com este nome já está no seu diário

linux.copy.versionvalue = versão do app: { $value }

linux.copy.viewdetails = ver detalhes

linux.copy.waitingforthesolstoneapptoanswerifyourdeskt = aguardando o app solstone responder. se a sua área de trabalho perguntar o que compartilhar, faça a sua escolha lá.

linux.copy.waitingforyoutoconfirmyourjournalsmark = aguardando você confirmar a marca do seu diário

linux.copy.waitingjournalupdate = aguardando uma atualização do diário

linux.copy.waitingreachjournal = aguardando o seu diário ficar acessível

linux.copy.waitingtosync = aguardando sincronizar

linux.copy.waitingvalue = aguardando sincronizar: { $value }

linux.copy.webaddressesturnsondesktopaccessibility = endereços web (ativa a acessibilidade da área de trabalho)

linux.copy.whatanswered = o que respondeu

linux.copy.windowtitles = títulos das janelas

linux.copy.windowtitlesleftoutofdesktopactivity = títulos de janela deixados de fora da atividade da área de trabalho

linux.copy.yesthisismyjournal = sim, este é o meu diário

linux.copy.your = seu

linux.copy.yourcurrentpairingstaysinuseuntilyouconfirm = o pareamento atual continua em uso até você confirmar esta marca.

linux.copy.yourjournalnotsetupyet = o seu diário, ainda não configurado

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap = a marca do seu diário está confirmada, mas o app solstone não conseguiu reiniciar. tente novamente.

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap2 = a marca do seu diário está confirmada, mas o app solstone precisa de atenção. verifique os detalhes e tente novamente.

linux.copy.yourjournalsmarkunavailablerightnow = a marca do seu diário, indisponível agora

linux.copy.yoursettingsaresavedbutthesolstoneappcouldn = as suas configurações estão salvas, mas o app solstone não conseguiu reiniciar. tente novamente.

linux.copy.yoursettingsaresavedrestartthesolstoneappto = as suas configurações estão salvas. reinicie o app solstone para usá-las agora.

linux.copy.yoursettingschangedoutsidethiswindowreadthem = as suas configurações mudaram fora desta janela. leia-as de novo antes de salvar.

linux.copy.yousaidthismarkdoesntmatchtheoneyourjourna2 = você disse que esta marca não é a mesma que o seu diário mostra. o pareamento atual continua em uso. obtenha um novo link de pareamento do seu diário, ou envie um e-mail para { $literal1 } e vamos ajudar.

linux.desktop.anothercopyisalreadyrunning = já há uma cópia do app solstone em execução (ela detém { $busname }), então esta não iniciou. para verificá-la, execute: { $statuscommand }

linux.desktop.clipboardcommandexitedunsuccessfully = o comando da área de transferência terminou sem sucesso

linux.desktop.couldnotopenyourjournalwaitforthesolstoneap = não foi possível abrir o seu diário. espere o app solstone reconectar e tente novamente.

linux.desktop.couldntcopyrunsolstonelinuxabouttoselectand = não foi possível copiar. execute `{ $literal1 } about` para selecionar e copiar as suas versões.

linux.desktop.couldntcopywithoutxinstallitorrunsolstonel = não foi possível copiar sem { $value1 }. instale-o ou execute `{ $literal1 } about` para selecionar e copiar as suas versões.

linux.desktop.observercommandmustberoutedbytherunloopowne = o comando do observador precisa ser encaminhado pelo dono do run-loop

linux.doctor.cantreachyourdesktopxlogoutandbackintore = não alcança a sua área de trabalho ({ $value1 }); saia da sessão e entre de novo para restaurá-la

linux.doctor.couldnotreachthesessionbustocheckthepaneli = não foi possível alcançar o barramento de sessão para verificar o ícone do painel

linux.doctor.couldnotreadloginsessionsx = não foi possível ler as sessões de login: { $error }

linux.doctor.couldnotstarttheprobex = não foi possível iniciar a sondagem: { $error }

linux.doctor.displaynotsetstartsolstonelinuxfromthex11gr = { $literal1 } não definido; inicie { $literal2 } a partir da sessão gráfica { $literal3 }

linux.doctor.followingsessionxwayland = seguindo a sessão { $session } (wayland)

linux.doctor.followingsessionxx11onx = seguindo a sessão { $session } (x11 em { $display })

linux.doctor.gnomeneedsanextensionrunsolstonelinuxpanelic = { $literal1 } precisa de uma extensão; execute { $literal2 }

linux.doctor.gstreamerinitializationfailedxinstallgstreamer = a inicialização de { $literal1 } falhou: { $error }; instale { $literal1 } 1.x

linux.doctor.label.desktopsession = sessão de área de trabalho

linux.doctor.label.fail = falha

linux.doctor.label.gstreamer = gstreamer

linux.doctor.label.na = n/a

linux.doctor.label.ok = ok

linux.doctor.label.panelicon = ícone do painel

linux.doctor.label.portal = xdg-desktop-portal

linux.doctor.label.pulse = pipewire (pulse)

linux.doctor.label.sessiontype = tipo de sessão

linux.doctor.label.synchealth = estado da sincronização

linux.doctor.label.systemduser = systemd --user

linux.doctor.label.warn = aviso

linux.doctor.label.x11capture = captura x11

linux.doctor.nodesktopsessionofyoursonthis = não há uma sessão de área de trabalho sua neste computador; a tela e o áudio precisam de uma

linux.doctor.nodesktopsessionofyoursonthiscomputernothing = não há uma sessão de área de trabalho sua neste computador; a tela e o áudio aguardam até você entrar aqui (uma sessão em que você entra remotamente não conta)

linux.doctor.notapplicablenognomeshellonthesessionbus = não se aplica (nenhum { $literal1 } Shell no barramento de sessão)

linux.doctor.notapplicablenox11display = não se aplica (nenhum display { $literal1 })

linux.doctor.notapplicablewaylandsession = não se aplica (sessão wayland)

linux.doctor.notregisterednotneededonx11usingximagesrc = não registrado; não é necessário em { $literal1 } (usando { $literal2 })

linux.doctor.okbrowserregistrationchromechromiumedgeandfir = ok{ $ws1 }registro do navegador{ $ws2 }chrome, chromium, edge e firefox

linux.doctor.okfirefoxsnapallowedtostartthesolstoneapp = ok{ $ws1 }firefox (snap){ $ws2 }com permissão para iniciar o app solstone

linux.doctor.okfirefoxsnapasksyouoncetoletitstarttheso = ok{ $ws1 }firefox (snap){ $ws2 }pede a sua permissão uma vez para que ele inicie o app solstone

linux.doctor.orgfreedesktopportaldesktopnotregisteredon = { $literal1 } não registrado no barramento de sessão; instale ou inicie { $literal2 }

linux.doctor.orgfreedesktopportaldesktopregisteredonsession = { $literal1 } registrado no barramento de sessão

linux.doctor.pipewiresrcvp8encandwebmmuxavailable = pipewiresrc, vp8enc e webmmux disponíveis

linux.doctor.probepanickedinspectservicelogsandretry = a sonda teve uma falha interna; inspecione os registros do serviço e tente novamente

linux.doctor.pulseaudiocompatibleserverreachable = servidor compatível com { $literal1 } acessível

linux.doctor.pulseaudiocompatibleserverunreachablexstartpip = servidor compatível com { $literal1 } inacessível: { $error }; inicie o { $literal2 } Pulse ou o { $literal1 }

linux.doctor.screenaudioanddesktopactivityareoff = a tela, o áudio e a atividade da área de trabalho estão desativados

linux.doctor.sessionbusprobefailedxstartagraphicalsession = a sondagem do barramento de sessão falhou: { $error }; inicie uma sessão gráfica e verifique se { $literal1 } está instalado

linux.doctor.sessionbusunreachablexstartagraphicalsession = barramento de sessão inacessível: { $error }; inicie uma sessão gráfica e verifique se { $literal1 } está instalado

linux.doctor.systemctlusernotreachableruninsideasystemdus = { $literal1 } inacessível; execute dentro de uma sessão do systemd da sua conta

linux.doctor.systemctlusernotreachablexruninsideasystemd = { $literal1 } inacessível: { $error }; execute dentro de uma sessão do systemd da sua conta

linux.doctor.thegnomeextensionisinstalledbutoffrunsolston = a extensão { $literal1 } está instalada, mas desativada; execute { $literal2 }

linux.doctor.thegnomeextensionisonbutnopaneliconyetlog = a extensão { $literal1 } está ativada, mas ainda sem ícone no painel; saia da sessão e entre de novo se continuar assim

linux.doctor.thepaneliconextensionisinstalledlogoutandba = a extensão do ícone do painel está instalada; saia da sessão e entre de novo para terminar

linux.doctor.thisdesktopcanshowthepanelicon = esta área de trabalho pode mostrar o ícone do painel

linux.doctor.timedoutafter2schecktheuserdbussessionand = tempo esgotado após 2s; verifique a sessão D-Bus de usuário e { $literal1 }

linux.doctor.unrecognizedsessiontypexwaylandorx11required = tipo de sessão não reconhecido '{ $value }'; { $literal1 } ou { $literal2 } necessário

linux.doctor.warnbrowserregistrationmissingoroutofdatefor = aviso{ $ws1 }registro do navegador{ $ws2 }ausente ou desatualizado para { $value1 }; inicie o app solstone para gravá-lo de novo

linux.doctor.warnchromiumsnapcantreachthesolstoneappasn = aviso{ $ws1 }chromium (snap){ $ws2 }não alcança o app solstone; um snap do chromium não tem como iniciá-lo. use chrome, edge ou firefox

linux.doctor.warnfirefoxsnapasksyouoncetoletitstartthe = aviso{ $ws1 }firefox (snap){ $ws2 }pede a sua permissão uma vez para que ele inicie o app solstone; o doctor não conseguiu ler o que você respondeu

linux.doctor.warnfirefoxsnaprefusedaskagain = aviso{ $ws1 }firefox (snap){ $ws2 }você disse à sua área de trabalho para não deixar o firefox iniciar o app solstone, então nada é recebido dele. para receber a pergunta de novo, execute:{ $ws3 }{ $command }

linux.doctor.warnxcantreachthesolstoneappfrominsideafl = aviso{ $ws1 }{ $id }{ $ws1 }não alcança o app solstone de dentro de um flatpak; use chrome, edge ou firefox instalado fora do flatpak

linux.doctor.wayland = wayland

linux.doctor.x11randrandximagesrcavailable = RandR de { $literal1 } e { $literal2 } disponíveis

linux.doctor.x11randrunavailablexcheckdisplayandxserverr = RandR de { $literal1 } indisponível: { $error }; verifique { $literal2 } e o suporte a RandR do servidor X

linux.doctor.x11usingximagesrccapture = x11 (usando captura { $literal1 })

linux.doctor.xcheckthatsystemdlogindisrunning = { $value1 }; verifique se { $literal1 } está em execução

linux.doctor.xdgsessiontypenotsetwaylandor = { $literal1 } não definido; { $literal2 } ou { $literal3 } necessário

linux.doctor.ximagesrcmissinginstallthegstreamergoodplugins = { $literal1 } ausente; instale o pacote de plugins good de { $literal2 }

linux.doctor.yourdesktopsessionisnttheoneinfrontofthes = a sua sessão de área de trabalho não é a que está em primeiro plano; a tela e o áudio aguardam até que seja

linux.export.savingfromjournal = salvando uma cópia do seu diário.

linux.folders.addfolder = adicionar uma pasta

linux.folders.addfolderplus = + adicionar uma pasta

linux.folders.allfolders = todas as pastas

linux.folders.alreadyadded = { $folder } já foi adicionada.

linux.folders.backfillstatus = os dias mais antigos são processados depois dos recentes. acompanhe o progresso no estado, no seu diário.

linux.folders.bringinmany = importar { $count } itens

linux.folders.bringinolder = importar arquivos mais antigos

linux.folders.bringinone = importar 1 item

linux.folders.cantreadmany = não foi possível ler { $count } arquivos.

linux.folders.cantreadone = não foi possível ler 1 arquivo.

linux.folders.checkingfolder = verificando esta pasta…

linux.folders.chooseatleastone = escolha pelo menos um tipo para importar.

linux.folders.choosefolder = escolher uma pasta

linux.folders.cli = pastas: { $state }

linux.folders.estgloss = arquivos alterados em até 5 minutos compartilham um segmento. arquivos só de detalhes não consomem pensamentos.

linux.folders.estheading = trabalho estimado no seu diário

linux.folders.estoffline = a estimativa do diário não está disponível enquanto o seu diário está offline. você ainda pode confirmar, e os arquivos aguardam neste computador.

linux.folders.facetheading = faceta (opcional)

linux.folders.facethelpactive = segmentos novos desta pasta vão para { $facet }.

linux.folders.facethelpnone = escolha uma faceta para adicioná-la a cada segmento desta pasta.

linux.folders.facethelpsetup = cada segmento desta pasta vai para { $facet }.

linux.folders.facetjournalupdate = atualize o seu diário para escolher uma faceta.

linux.folders.facetnone = nenhuma

linux.folders.facetoffline = facetas indisponíveis enquanto o seu diário está offline.

linux.folders.facetunpaired = conecte um diário para escolher uma faceta.

linux.folders.fallbackmany = não foi possível adicionar o conteúdo de { $count } arquivos, então só os detalhes entraram.

linux.folders.fallbackone = não foi possível adicionar o conteúdo de 1 arquivo, então só os detalhes entraram.

linux.folders.finishsetup = termine de configurar { $folder }.

linux.folders.intro = enquanto isto está ativado, o app solstone recebe as alterações das pastas que você escolhe e as adiciona ao seu diário em segmentos de cinco minutos.

linux.folders.journalupdate = aguardando uma atualização do diário. as alterações aguardam neste computador.

linux.folders.kind.documents = documentos

linux.folders.kind.documents.desc = PDFs e documentos mais longos. as revisões entram depois de uma hora sem salvamentos.

linux.folders.kind.notes = notas

linux.folders.kind.notes.desc = notas em markdown e texto. as alterações entram conforme você edita.

linux.folders.kind.other = outros arquivos (só nomes e detalhes)

linux.folders.kind.other.desc = instaladores, áudio, vídeo e outros arquivos. só entram nomes, tamanhos e detalhes do arquivo, nunca o conteúdo.

linux.folders.kind.photos = fotos

linux.folders.kind.photos.desc = fotos e outras imagens.

linux.folders.kind.screenshots = capturas de tela

linux.folders.kind.screenshots.desc = capturas de tela salvas nesta pasta.

linux.folders.kind.transcripts = transcrições

linux.folders.kind.transcripts.desc = legendas e transcrições salvas.

linux.folders.kindsgoingforward = as alterações nestes tipos valem daqui para a frente. o que já está no seu diário permanece.

linux.folders.label = pastas

linux.folders.many = { $count } pastas

linux.folders.missing = { $folder } não está mais neste computador.

linux.folders.mount.confirmaction = ler desta unidade montada

linux.folders.mount.confirmempty = isto permite que o app solstone leia os arquivos desta pasta que possam corresponder às suas escolhas, nesta unidade montada, o que pode baixá-los pela rede, e adicione ao seu diário os que corresponderem. só são lidos os arquivos que possam corresponder aos tipos e ao intervalo que você escolheu, alguns de cada vez. o app solstone remove cada cópia temporária assim que o arquivo está no seu diário, enquanto qualquer cópia que a própria unidade montada guarda em cache permanece até a unidade montada limpá-la.

linux.folders.mount.confirmsize = { $count ->
    [one] isto permite que o app solstone leia { $formatted } arquivo (cerca de { $size }) desta unidade montada, o que pode baixá-lo pela rede, e o adicione ao seu diário se corresponder. só são lidos os arquivos que possam corresponder aos tipos e ao intervalo que você escolheu, alguns de cada vez. o app solstone remove a cópia temporária dele assim que o arquivo está no seu diário, enquanto qualquer cópia que a própria unidade montada guarda em cache permanece até a unidade montada limpá-la.
    [many] isto permite que o app solstone leia { $formatted } de arquivos (cerca de { $size }) desta unidade montada, o que pode baixá-los pela rede, e adicione ao seu diário os que corresponderem. só são lidos os arquivos que possam corresponder aos tipos e ao intervalo que você escolheu, alguns de cada vez. o app solstone remove cada cópia temporária assim que o arquivo está no seu diário, enquanto qualquer cópia que a própria unidade montada guarda em cache permanece até a unidade montada limpá-la.
   *[other] isto permite que o app solstone leia { $formatted } arquivos (cerca de { $size }) desta unidade montada, o que pode baixá-los pela rede, e adicione ao seu diário os que corresponderem. só são lidos os arquivos que possam corresponder aos tipos e ao intervalo que você escolheu, alguns de cada vez. o app solstone remove cada cópia temporária assim que o arquivo está no seu diário, enquanto qualquer cópia que a própria unidade montada guarda em cache permanece até a unidade montada limpá-la.
}

linux.folders.mount.confirmtitle = ler arquivos desta unidade montada?

linux.folders.mount.heading = arquivos nesta unidade montada

linux.folders.mount.holdbackoff = { $count ->
    [one] { $formatted } arquivo ({ $size }) aguardando uma nova tentativa depois de um erro de leitura.
    [many] { $formatted } de arquivos ({ $size }) aguardando uma nova tentativa depois de um erro de leitura.
   *[other] { $formatted } arquivos ({ $size }) aguardando uma nova tentativa depois de um erro de leitura.
}

linux.folders.mount.holdmetered = { $count ->
    [one] { $formatted } arquivo ({ $size }) aguardando uma conexão sem limite de dados.
    [many] { $formatted } de arquivos ({ $size }) aguardando uma conexão sem limite de dados.
   *[other] { $formatted } arquivos ({ $size }) aguardando uma conexão sem limite de dados.
}

linux.folders.mount.holdpowersaver = { $count ->
    [one] { $formatted } arquivo ({ $size }) aguardando o modo de economia de energia ficar desativado.
    [many] { $formatted } de arquivos ({ $size }) aguardando o modo de economia de energia ficar desativado.
   *[other] { $formatted } arquivos ({ $size }) aguardando o modo de economia de energia ficar desativado.
}

linux.folders.mount.holdsleeping = { $count ->
    [one] { $formatted } arquivo ({ $size }) aguardando este computador acordar.
    [many] { $formatted } de arquivos ({ $size }) aguardando este computador acordar.
   *[other] { $formatted } arquivos ({ $size }) aguardando este computador acordar.
}

linux.folders.mount.offnote = ler um arquivo numa unidade montada pode baixá-lo pela rede, então o app solstone não lê arquivos da unidade montada até você ativar isto.

linux.folders.mount.onnote = só são lidos os arquivos que possam corresponder aos tipos e ao intervalo que você escolheu, alguns de cada vez. qualquer cópia que a própria unidade montada guarda em cache permanece até a unidade montada limpá-la.

linux.folders.mount.previewoff = { $count ->
    [one] { $formatted } arquivo ({ $size }) nesta unidade montada ainda não pode entrar porque a leitura dela está desativada.
    [many] { $formatted } de arquivos ({ $size }) nesta unidade montada ainda não podem entrar porque a leitura dela está desativada.
   *[other] { $formatted } arquivos ({ $size }) nesta unidade montada ainda não podem entrar porque a leitura dela está desativada.
}

linux.folders.mount.previewon = { $count ->
    [one] inclui { $formatted } arquivo ({ $size }) para ler desta unidade montada.
    [many] inclui { $formatted } de arquivos ({ $size }) para ler desta unidade montada.
   *[other] inclui { $formatted } arquivos ({ $size }) para ler desta unidade montada.
}

linux.folders.mount.reading = { $count ->
    [one] lendo { $formatted } arquivo ({ $size }) desta unidade montada.
    [many] lendo { $formatted } de arquivos ({ $size }) desta unidade montada.
   *[other] lendo { $formatted } arquivos ({ $size }) desta unidade montada.
}

linux.folders.mount.toggle = ler arquivos desta unidade montada

linux.folders.mount.waitingoff = { $count ->
    [one] { $formatted } arquivo ({ $size }) aguarda porque a leitura desta unidade montada está desativada.
    [many] { $formatted } de arquivos ({ $size }) aguardam porque a leitura desta unidade montada está desativada.
   *[other] { $formatted } arquivos ({ $size }) aguardam porque a leitura desta unidade montada está desativada.
}

linux.folders.needattentionmany = { $count } pastas precisam de atenção

linux.folders.norepeat = itens que já estão no seu diário não são importados de novo.

linux.folders.nothinguntilconfirm = nada desta pasta entra até você confirmar.

linux.folders.off = esta pasta está desativada. o que já está no seu diário permanece.

linux.folders.oneintro = enquanto isto está ativado, o app solstone recebe as alterações de { $folder } e as adiciona ao seu diário em segmentos de cinco minutos.

linux.folders.openfolder = abrir { $folder }

linux.folders.otheroff = só os tipos que você escolhe vão para o seu diário. se um desses arquivos for grande demais ou não puder ser lido, só o nome e os detalhes entram.

linux.folders.otheron = para arquivos fora dos tipos que você escolhe, inclusive tipos não reconhecidos, só nomes e detalhes vão para o seu diário. arquivos dos tipos que você escolhe que são grandes demais ou não podem ser lidos também entram como nomes e detalhes.

linux.folders.overlapbody = arquivos nos dois lugares podem entrar no seu diário duas vezes. você pode escolher outra pasta ou usar esta mesmo assim.

linux.folders.overlapchoose = escolher outra pasta

linux.folders.overlapoverride = usar esta pasta mesmo assim

linux.folders.pausedcomputer = as alterações aguardam neste computador.

linux.folders.pausedfolder = você pausou a sincronização desta pasta. as alterações aguardam neste computador até você retomar.

linux.folders.photos.chooseinjournal = escolher o que entra

linux.folders.photos.chooseolderinjournal = escolher fotos mais antigas no seu diário

linux.folders.photos.exportgeneric = isto parece uma exportação de fotos. abra o seu diário para ver os detalhes.

linux.folders.photos.exporttakeout = isto parece uma exportação do Google Takeout. abra o seu diário para ver os detalhes.

linux.folders.photos.futureonlynote = vale para fotos novas adicionadas daqui para a frente. as fotos mais antigas continuam como estão, a menos que você as analise para escolher no seu diário.

linux.folders.photos.heading = fotos nesta pasta

linux.folders.photos.interpretation = que tipo de pasta é esta

linux.folders.photos.interpretationnote = coleções pessoais de fotos deixam o seu diário escolher entre as fotos com data nesta pasta. pastas mistas deixam as fotos de fora, a menos que tenham data e uma avaliação positiva, legenda ou palavras-chave, ou que você as inclua no seu diário.

linux.folders.photos.keeporiginals = manter os arquivos originais das fotos

linux.folders.photos.keeporiginalsnote = cópias pequenas das fotos escolhidas entram por padrão. ativar isto mantém os arquivos originais (até 64 MB, em formatos aceitos) daqui para a frente, para fotos escolhidas a partir de agora. as fotos que já estão no seu diário continuam como estão.

linux.folders.photos.mixed = pasta mista

linux.folders.photos.openjournal = abrir no seu diário

linux.folders.photos.personal = coleção pessoal de fotos

linux.folders.photos.scanolder = analisar fotos mais antigas

linux.folders.photos.setupintro = o app solstone analisa primeiro os detalhes das fotos para o seu diário contar o que há aqui. fotos novas correspondentes chegam daqui para a frente, e as fotos mais antigas continuam como estão até você escolher até onde voltar no seu diário.

linux.folders.photos.spanactivityonly = este intervalo cobre todo o resto desta pasta. as fotos mais antigas permanecem como estão.

linux.folders.photos.status = { $count ->
    [one] { $inJournal } de { $selected } foto escolhida no seu diário
    [many] { $inJournal } de { $selected } de fotos escolhidas no seu diário
   *[other] { $inJournal } de { $selected } fotos escolhidas no seu diário
}

linux.folders.photos.statuschoose = análise concluída. abra o seu diário para ver as contagens e escolher o que entra.

linux.folders.photos.statusinjournal = { $count ->
    [one] { $display } foto no seu diário
    [many] { $display } de fotos no seu diário
   *[other] { $display } fotos no seu diário
}

linux.folders.photos.statusnewonlyolder = aguardando fotos novas. abra o seu diário para ver as contagens e escolher fotos mais antigas.

linux.folders.photos.statusnone = ainda não há fotos escolhidas.

linux.folders.photos.statusolderscanned = fotos mais antigas analisadas. abra o seu diário para ver as contagens e escolher até onde voltar.

linux.folders.photos.statusoriginals = { $count ->
    [one] { $display } arquivo original escolhido
    [many] { $display } de arquivos originais escolhidos
   *[other] { $display } arquivos originais escolhidos
}

linux.folders.photos.statuspaused = a seleção de fotos está em pausa. nenhuma foto está entrando.

linux.folders.photos.statusscanning = analisando os detalhes das fotos… nenhuma foto chega durante a análise.

linux.folders.photos.statusscanpaused = análise das fotos em pausa. retome para concluir a análise dos detalhes.

linux.folders.photos.statusundated = { $count ->
    [one] { $display } foto sem a data em que foi tirada. revise no seu diário.
    [many] { $display } de fotos sem a data em que foram tiradas. revise no seu diário.
   *[other] { $display } fotos sem a data em que foram tiradas. revise no seu diário.
}

linux.folders.photos.statuswaitingnew = aguardando fotos novas.

linux.folders.photos.unavailablecount = { $count ->
    [one] { $display } foto indisponível
    [many] { $display } de fotos indisponíveis
   *[other] { $display } fotos indisponíveis
}

linux.folders.photos.useselection = escolher fotos com o seu diário

linux.folders.photos.useselectionoff = as fotos que já existem permanecem como estão. ativar isto vale só para fotos novas adicionadas daqui para a frente.

linux.folders.photos.useselectionon = o app solstone lê os detalhes das fotos para o seu diário poder escolher quais fotos importar antes de o app ler os arquivos completos.

linux.folders.photos.waitingdevice = { $count ->
    [one] { $display } foto aguardando neste computador
    [many] { $display } de fotos aguardando neste computador
   *[other] { $display } fotos aguardando neste computador
}

linux.folders.preview = prévia

linux.folders.previewfailed = não foi possível ler esta pasta para contar o que há dentro.

linux.folders.previewzero = 0 itens existentes selecionados

linux.folders.refused = o app solstone não consegue abrir esta pasta. escolha outra pasta.

linux.folders.remove = remover a pasta

linux.folders.removebody = nada mais desta pasta vai entrar no seu diário. o que já está no seu diário continua lá, e nada em { $folder } muda.

linux.folders.removeheading = remover { $folder } do app solstone?

linux.folders.scopenote = inclui subpastas. downloads não terminados aguardam até terminarem; arquivos ocultos são ignorados.

linux.folders.startfromtoday = começar a partir de hoje

linux.folders.stays = o que já está no seu diário permanece se você excluir um arquivo da pasta, pausar ou desativar isto.

linux.folders.two = { $first }, { $second }

linux.folders.unmounted = { $folder } não está montada agora.

linux.folders.unpaired = as alterações aguardam neste computador até você conectar um diário.

linux.folders.unreadable = não é possível ler { $folder }.

linux.folders.waiting = { $count } aguardando sincronizar

linux.folders.whatcomesin = o que entra

linux.glow.close.a11y = fechar o glow

linux.glow.editor.placeholder.a11y = pensamento digitado

linux.glow.guide.desktop.body = no modo de voz, o seu microfone está ativado, e o que você compartilha vai direto para o seu diário. os glows também ensinam o seu diário a reconhecer a sua própria voz.

linux.glow.guide.desktop.cta = entendi

linux.glow.guide.desktop.title = como o glow funciona

linux.glow.guide.footer.desktop = digitar silencia o microfone. trocar de janela, minimizar ou bloquear a tela também encerra o glow.

linux.glow.guide.motion.pause.a11y = pausar animações

linux.glow.guide.motion.play.a11y = reproduzir animações

linux.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W ou passe o cursor no × do canto superior direito

linux.glow.guide.tile.finish.title = concluir

linux.glow.guide.tile.open.caption.linux = Ctrl+G no app · bandeja ou configurações do glow

linux.glow.guide.tile.open.title = abrir um glow

linux.glow.guide.tile.type.caption.desktop = clique no meio ou comece a digitar

linux.glow.guide.tile.type.title = digitar em vez disso

linux.glow.guide.tile.voice.caption.winlinux = clique na borda ou Ctrl+Shift+M

linux.glow.guide.tile.voice.title = voltar à voz

linux.glow.home.action.hint.desktop = abre um espaço privado para falar ou digitar no seu diário

linux.glow.menu.item = abrir o glow

linux.glow.mode.type.a11y = mudar para a digitação

linux.glow.mode.voice.a11y = mudar para a voz

linux.glow.name = glow

linux.glow.settings.guide.button = mostrar como o glow funciona

linux.glow.settings.inputs.heading = entradas

linux.glow.settings.mic.default = padrão do sistema

linux.glow.settings.mic.label = microfone

linux.glow.settings.mic.listfailed = não foi possível listar os microfones

linux.glow.settings.mic.none = nenhum microfone encontrado

linux.glow.settings.mic.selectedmissing = { $name } não está conectado

linux.glow.settings.savefailed = não foi possível salvar as configurações do glow. tente novamente daqui a pouco.

linux.glow.settings.scene.garden = jardim

linux.glow.settings.scene.heading = cena

linux.glow.settings.scene.stars = estrelas

linux.glow.settings.sensitivity.heading = sensibilidade à voz

linux.glow.settings.sensitivity.help = o quanto a cena responde a uma voz baixa.

linux.glow.settings.sensitivity.reset = redefinir para 3x

linux.glow.state.miclost = microfone desconectado · mudou para a digitação

linux.glow.state.micmissing = nenhum microfone encontrado · só digitação

linux.glow.state.micselectedmissing = o microfone selecionado não está conectado · só digitação

linux.glow.state.micunavailable = o microfone não está disponível · só digitação

linux.glow.state.notready = o glow ainda não está pronto neste dispositivo. ainda precisa terminar a configuração a partir do seu diário.

linux.glow.state.notready.retry = tentar novamente

linux.glow.state.openfailed = não foi possível abrir o glow agora. tente novamente daqui a pouco.
linux.glow.state.nolock = o glow não pode abrir: não dá para verificar o bloqueio de tela. ver detalhes
linux.glow.state.nolock.details = detalhes para o suporte:
linux.glow.state.nolock.explain = o glow só abre quando o app consegue saber se sua tela está bloqueada, para poder fechar quando você a bloquear. o app não conseguiu descobrir isso neste computador. para ajuda, visite { $url }.
linux.glow.state.nolock.notice = o glow não pode abrir porque o app não consegue saber quando sua tela está bloqueada. abra o app solstone e escolha glow para ver detalhes.

linux.glow.state.savefailed.generic = não foi possível salvar um glow neste dispositivo. tente novamente daqui a pouco.

linux.glow.state.savefailed.storagefull = não foi possível salvar um glow porque o armazenamento está cheio. libere espaço neste dispositivo e tente novamente.

linux.glow.state.sendconflict = não foi possível adicionar um glow ao seu diário, e ele permaneceu neste dispositivo.

linux.health.idleconfirmingwithyourjournal = inativo, confirmando com o seu diário

linux.health.idleconnected = inativo, conectado

linux.health.idleconnecting = inativo, conectando

linux.health.idleconnectionunavailableheldonthisdevice = inativo, conexão indisponível (retido neste dispositivo)

linux.health.idleconnectionunavailableheldonthisdevice2 = inativo, conexão indisponível, retido neste dispositivo

linux.health.idlenostatus = inativo, sem estado

linux.health.idleofflineheldonthisdevice = inativo, offline (retido neste dispositivo)

linux.health.idleofflineheldonthisdevice2 = inativo, offline, retido neste dispositivo

linux.health.idlepairagain = inativo, parear de novo

linux.health.idlepairingnotsaved = inativo, pareamento não salvo

linux.health.idlepairingrequired = inativo, pareamento necessário

linux.health.idlepairingunsafe = inativo, pareamento inseguro

linux.health.idlesyncing = inativo, sincronizando

linux.health.idlesyncuptodate = inativo, sincronização em dia

linux.health.idleupdaterequired = inativo, atualização necessária

linux.health.journalmark = o seu diário:{ $ws1 }{ $paired }

linux.health.markclaim = { $spoken }{ $ws1 }({ $claim })

linux.health.markclaimed = declarada, não verificada

linux.health.n0pending = 0 pendentes

linux.health.noidentitypresented = nenhuma identidade apresentada

linux.health.onconfirmingwithyourjournal = ativado, confirmando com o seu diário

linux.health.onconnected = ativado, conectado

linux.health.onconnecting = ativado, conectando

linux.health.onconnectionunavailableheldonthisdevice = ativado, conexão indisponível (retido neste dispositivo)

linux.health.onconnectionunavailableheldonthisdevice2 = ativado, conexão indisponível, retido neste dispositivo

linux.health.onnostatus = ativado, sem estado

linux.health.onofflineheldonthisdevice = ativado, offline (retido neste dispositivo)

linux.health.onofflineheldonthisdevice2 = ativado, offline, retido neste dispositivo

linux.health.onpairagain = ativado, parear de novo

linux.health.onpairingnotsaved = ativado, pareamento não salvo

linux.health.onpairingrequired = ativado, pareamento necessário

linux.health.onpairingunsafe = ativado, pareamento inseguro

linux.health.onsyncing = ativado, sincronizando

linux.health.onsyncuptodate = ativado, sincronização em dia

linux.health.onupdaterequired = ativado, atualização necessária

linux.health.pendingunconfirmed = pendente não confirmado

linux.health.sighting = { $header }:{ $ws1 }o que respondeu:{ $ws2 }{ $answer }{ $ws3 }{ $paired }{ $footer }

linux.health.syncconfirmingwithyourjournal = sincronização: confirmando com o seu diário

linux.health.syncconnecteduptodate = sincronização: conectado; em dia

linux.health.syncconnecting = sincronização: conectando

linux.health.syncconnectingwaitwhilethisdeviceconnectstoy = sincronização: conectando; espere enquanto este dispositivo se conecta ao seu diário

linux.health.syncconnectionunavailableheldonthisdevice = sincronização: conexão indisponível; retido neste dispositivo

linux.health.syncconnectionunavailableheldonthisdevicerest = sincronização: conexão indisponível; retido neste dispositivo; reinicie o app solstone; se isto continuar, pareie este dispositivo de novo

linux.health.syncconnectionunavailablerestartthesolstoneapp = sincronização: conexão indisponível; reinicie o app solstone; se isto continuar, pareie este dispositivo de novo

linux.health.synchealthconnectingwaitwhilethisdeviceconnec = estado da sincronização: conectando; espere enquanto este dispositivo se conecta ao seu diário

linux.health.synchealthconnectionunavailablerestartthesolst = estado da sincronização: conexão indisponível; reinicie o app solstone; se isto continuar, pareie este dispositivo de novo

linux.health.synchealthofflineheldonthisdevicewillretry = estado da sincronização: offline; retido neste dispositivo; vai tentar de novo

linux.health.synchealthpairingnotsavedfixthisdevicespair = estado da sincronização: pareamento não salvo; corrija as permissões de pareamento deste dispositivo e reinicie o app solstone

linux.health.synchealthpairingunsaferepairthisdevicespair = estado da sincronização: pareamento inseguro; repare o pareamento deste dispositivo e reinicie o app solstone

linux.health.synchealthpairthisdevicewithyourjournal = estado da sincronização: pareie este dispositivo com o seu diário

linux.health.synchealthpairthisdevicewithyourjournalagain = estado da sincronização: pareie este dispositivo com o seu diário de novo

linux.health.synchealthupdaterequiredupdatethesolstoneapp = estado da sincronização: atualização necessária; atualize o app solstone

linux.health.synchealthwaiting = estado da sincronização: conectado; aguardando sincronizar

linux.health.synchealthwaitwhilethisdeviceconfirmswithyou = estado da sincronização: espere enquanto este dispositivo confirma com o seu diário

linux.health.synchealthyourjournalisreceivingnotconfirmed = estado da sincronização: sincronizando; ainda não confirmado pelo seu diário

linux.health.syncingfallback = sincronizando...

linux.health.syncnostatus = sincronização: sem estado

linux.health.syncnostatusfromthesolstoneapprightnow = sincronização: sem estado do app solstone agora

linux.health.syncnostatusthesolstoneappisnotrunningorha = sincronização: sem estado; o app solstone não está em execução, ou ainda não tem estado

linux.health.syncofflineheldonthisdevicewillretry = sincronização: offline; retido neste dispositivo; vai tentar de novo

linux.health.syncofflinewillretry = sincronização: offline; vai tentar de novo

linux.health.syncpairagain = sincronização: parear de novo

linux.health.syncpairagainpairthisdevicewithyourjournala = sincronização: parear de novo; pareie este dispositivo com o seu diário de novo

linux.health.syncpairingnotsaved = sincronização: pareamento não salvo

linux.health.syncpairingnotsavedfixthisdevicespairingper = sincronização: pareamento não salvo; corrija as permissões de pareamento deste dispositivo e reinicie o app solstone

linux.health.syncpairingrequired = sincronização: pareamento necessário

linux.health.syncpairingrequiredpairthisdevicewithyourjou = sincronização: pareamento necessário; pareie este dispositivo com o seu diário

linux.health.syncpairingunsafe = sincronização: pareamento inseguro

linux.health.syncpairingunsaferepairthisdevicespairingand = sincronização: pareamento inseguro; repare o pareamento deste dispositivo e reinicie o app solstone

linux.health.syncpairthisdevicewithyourjournal = sincronização: pareie este dispositivo com o seu diário

linux.health.syncpairthisdevicewithyourjournalagain = sincronização: pareie este dispositivo com o seu diário de novo

linux.health.syncprogress = sincronização: { $progress }

linux.health.syncsyncingyourjournalisreceivingnotconfirmed = sincronização: sincronizando; ainda não confirmado pelo seu diário

linux.health.syncupdaterequiredupdatethesolstoneapp = sincronização: atualização necessária; atualize o app solstone

linux.health.syncupdatethesolstoneapp = sincronização: atualize o app solstone

linux.health.syncuptodate = sincronização: em dia

linux.health.syncwaiting = sincronização: conectado; aguardando sincronizar

linux.health.syncwaitwhilethisdeviceconfirmswithyourjourn = sincronização: espere enquanto este dispositivo confirma com o seu diário

linux.health.syncwaitwhilethisdeviceconnectstoyourjournal = sincronização: espere enquanto este dispositivo se conecta ao seu diário

linux.health.thesolstoneappisnotrunningorhasnostatusyet = o app solstone não está em execução, ou ainda não tem estado

linux.health.unknownjournalseenatx = diário desconhecido visto em { $address }

linux.health.unknownjournalseenthroughtherelay = diário desconhecido visto por meio do retransmissor

linux.health.uptodateat = estado da sincronização: em dia em { $timestamp }

linux.health.waitingforyoutoconfirmyourjournalsmarknothi = aguardando você confirmar a marca do seu diário. nada do que aguarda vai para o seu diário até você fazer isso.{ $ws1 }quando quiser, execute: { $literal2 }

linux.home.addmoresub = este computador, o seu diário, importações

linux.home.discoverynotnow = agora não

linux.home.discoveryobsidianheading = encontrado neste computador: Obsidian

linux.home.discoveryobsidianmany = { $count ->
    [one] { $display } cofre disponível. escolha um para importar notas para o seu diário.
    [many] { $display } de cofres disponíveis. escolha um para importar notas para o seu diário.
   *[other] { $display } cofres disponíveis. escolha um para importar notas para o seu diário.
}

linux.home.discoveryobsidianone = configure o Obsidian para importar notas de { $vault } para o seu diário.

linux.home.discoveryturnon = configurar

linux.home.tile.a11y.hint = abre este tile

linux.home.tile.a11y.kind = tile

linux.home.tile.a11y.moved = movido para a posição { $position } de { $count }

linux.home.tile.menu.earlier = mover para antes

linux.home.tile.menu.later = mover para depois

linux.home.tile.menu.unpin = remover do início

linux.home.tile.offline = abre quando houver conexão

linux.home.tile.origin.agent = feito por { $agent }

linux.home.tile.origin.file = adicionado de um arquivo

linux.home.tile.origin.record = de @{ $handle }

linux.home.tile.origin.record.nohandle = um tile público

linux.import.allhistory = todo o histórico de importação no seu diário

linux.import.attention = precisa de atenção

linux.import.cancel.a11y = cancelar { $name }

linux.import.cannotconvert = este dispositivo não consegue converter esta foto

linux.import.checkingdetail = verificando o arquivo completo

linux.import.checkingfile = verificando arquivo

linux.import.delivered = chegou ao seu diário

linux.import.discovery.a11ydismiss = dispensar { $name }

linux.import.discovery.a11yimport = importar { $name }

linux.import.discovery.a11yimportblogger = importar Blogger de { $name }

linux.import.discovery.a11yimportkeep = importar Google Keep de { $name }

linux.import.discovery.a11yimportkeepblogger = importar Google Keep e Blogger de { $name }

linux.import.discovery.a11yrecover = mostrar { $name } de novo

linux.import.discovery.a11yreveal = mostrar { $name } nos arquivos

linux.import.discovery.actioncancel = cancelar

linux.import.discovery.actioncheckagain = verificar de novo

linux.import.discovery.actioncheckanother = verificar outra pasta…

linux.import.discovery.actioncheckdefault = verificar { $folder }

linux.import.discovery.actionchecknow = verificar agora

linux.import.discovery.actionchooseanother = escolher outra pasta…

linux.import.discovery.actionchoosefolder = escolher uma pasta…

linux.import.discovery.actionchooselocal = escolher uma pasta local…

linux.import.discovery.actionclose = fechar resultados

linux.import.discovery.actiondismiss = dispensar

linux.import.discovery.actionimport = importar…

linux.import.discovery.actionimportblogger = importar Blogger…

linux.import.discovery.actionimportkeep = importar Google Keep…

linux.import.discovery.actionimportkeepblogger = importar Google Keep e Blogger…

linux.import.discovery.actionreveal = mostrar nos arquivos

linux.import.discovery.actionshowagain = mostrar de novo

linux.import.discovery.actionswitchrepeat = trocar as verificações repetidas para { $folder }

linux.import.discovery.actiontryagain = tentar novamente

linux.import.discovery.actionturnoff = desativar

linux.import.discovery.alldismissed = todas as sugestões desta verificação foram dispensadas.

linux.import.discovery.cancelled = verificação cancelada.

linux.import.discovery.checkedheader = pasta { $folder } verificada · { $when }

linux.import.discovery.checkingdetail = lendo nomes de arquivo e listas de arquivos dentro de ZIP locais.

linux.import.discovery.checkingfolder = verificando { $folder }…

linux.import.discovery.confirmbtnentire = importar o arquivo inteiro

linux.import.discovery.confirmbtnfile = importar arquivo

linux.import.discovery.confirmbtnleave = deixar aqui

linux.import.discovery.confirmbtnsendentire = enviar o arquivo inteiro

linux.import.discovery.confirmdestination = destino

linux.import.discovery.confirmhealthsized = o arquivo inteiro de { $size } vai para o seu diário para processamento de importação. o seu diário guarda o arquivo por uma hora para você ver a prévia e confirmar antes de adicionar qualquer coisa, e remove a cópia enviada automaticamente quando a execução termina.

linux.import.discovery.confirmhealthunsized = o arquivo inteiro vai para o seu diário para processamento de importação. o seu diário guarda o arquivo por uma hora para você ver a prévia e confirmar antes de adicionar qualquer coisa, e remove a cópia enviada automaticamente quando a execução termina.

linux.import.discovery.confirmmixedbloggersized = o arquivo inteiro de { $size } vai para o seu diário para processamento de importação, embora esta importação só importe o Blogger. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmmixedbloggerunsized = o arquivo inteiro vai para o seu diário para processamento de importação, embora esta importação só importe o Blogger. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmmixedgeminisized = o arquivo inteiro de { $size } vai para o seu diário para processamento de importação, embora esta importação só importe a atividade do Gemini. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina, a menos que manter originais esteja ativado para o Gemini no seu diário.

linux.import.discovery.confirmmixedgeminiunsized = o arquivo inteiro vai para o seu diário para processamento de importação, embora esta importação só importe a atividade do Gemini. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina, a menos que manter originais esteja ativado para o Gemini no seu diário.

linux.import.discovery.confirmmixedkeepbloggersized = o arquivo inteiro de { $size } vai para o seu diário para processamento de importação, embora esta importação só importe o Google Keep e o Blogger. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmmixedkeepbloggerunsized = o arquivo inteiro vai para o seu diário para processamento de importação, embora esta importação só importe o Google Keep e o Blogger. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmmixedkeepsized = o arquivo inteiro de { $size } vai para o seu diário para processamento de importação, embora esta importação só importe o Google Keep. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmmixedkeepunsized = o arquivo inteiro vai para o seu diário para processamento de importação, embora esta importação só importe o Google Keep. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmregularautoremovesized = este arquivo de { $size } vai para o seu diário para processamento de importação. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmregularautoremoveunsized = este arquivo vai para o seu diário para processamento de importação. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmregularkeepablesized = este arquivo de { $size } vai para o seu diário para processamento de importação. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina, a menos que manter originais esteja ativado para este formato no seu diário.

linux.import.discovery.confirmregularkeepableunsized = este arquivo vai para o seu diário para processamento de importação. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina, a menos que manter originais esteja ativado para este formato no seu diário.

linux.import.discovery.confirmwithphotosbloggersized = o arquivo inteiro de { $size } vai para o seu diário para processamento de importação, incluindo o Google Fotos. esta importação só importa o Blogger, nunca o Google Fotos. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmwithphotosbloggerunsized = o arquivo inteiro vai para o seu diário para processamento de importação, incluindo o Google Fotos. esta importação só importa o Blogger, nunca o Google Fotos. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmwithphotoskeepbloggersized = o arquivo inteiro de { $size } vai para o seu diário para processamento de importação, incluindo o Google Fotos. esta importação só importa o Google Keep e o Blogger, nunca o Google Fotos. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmwithphotoskeepbloggerunsized = o arquivo inteiro vai para o seu diário para processamento de importação, incluindo o Google Fotos. esta importação só importa o Google Keep e o Blogger, nunca o Google Fotos. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmwithphotoskeepsized = o arquivo inteiro de { $size } vai para o seu diário para processamento de importação, incluindo o Google Fotos. esta importação só importa o Google Keep, nunca o Google Fotos. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.confirmwithphotoskeepunsized = o arquivo inteiro vai para o seu diário para processamento de importação, incluindo o Google Fotos. esta importação só importa o Google Keep, nunca o Google Fotos. o seu diário verifica o arquivo e remove a cópia enviada automaticamente quando a importação termina.

linux.import.discovery.defermark = confirme a marca do seu diário antes de procurar exportações. você ainda pode escolher arquivos manualmente.

linux.import.discovery.deferoffline = seu diário não está acessível agora, então este app não consegue confirmar quais formatos de exportação ele aceita. escolha arquivos manualmente ou tente novamente quando houver conexão.

linux.import.discovery.deferunpaired = conecte um diário para encontrar exportações aqui. o seu diário informa a este app quais formatos ele aceita. você ainda pode escolher arquivos manualmente.

linux.import.discovery.deferunsupported = atualize o seu diário para encontrar aqui as exportações compatíveis. você ainda pode escolher arquivos manualmente.

linux.import.discovery.detailsb1 = olha apenas os arquivos diretamente dentro da pasta que você escolhe e as listas de arquivos dentro dos arquivos ZIP locais ali.

linux.import.discovery.detailsb2 = nunca lê o conteúdo das entradas, nunca extrai arquivos compactados e nunca envia nomes de arquivo, caminhos ou correspondências para fora deste computador.

linux.import.discovery.detailsb3 = ignora espaços reservados só na nuvem, downloads ativos, arquivos ocultos, links e arquivos compactados criptografados ou ilegíveis.

linux.import.discovery.detailsb4 = fica separado das suas pastas em sincronização; desativar a verificação deixa essas pastas sem alteração.

linux.import.discovery.detailstoggle = o que a verificação olha

linux.import.discovery.dismissedtoggle = dispensadas ({ $count })

linux.import.discovery.emptyclean = nenhuma exportação compatível encontrada em { $folder }.

linux.import.discovery.emptypartial = nenhuma exportação compatível encontrada em { $folder }, embora alguns itens não tenham podido ser verificados.

linux.import.discovery.heading = encontrar exportações

linux.import.discovery.issueaccess = o app solstone não conseguiu abrir este item. verifique as permissões da pasta ou escolha outra pasta.

linux.import.discovery.issuechanged = este item mudou desde a última verificação. revise os detalhes atualizados e escolha de novo.

linux.import.discovery.issuefailed = não foi possível preparar este item para importação. verifique de novo e tente mais uma vez.

linux.import.discovery.issuegone = esse item não está mais em { $folder }. verifique de novo para atualizar a lista.

linux.import.discovery.issueunavailable = não foi possível confirmar o seu diário para esta importação. verifique a conexão com o seu diário e tente novamente.

linux.import.discovery.kindblogger = possível exportação do Blogger

linux.import.discovery.kindchat = possível exportação de chat

linux.import.discovery.kindenex = possível exportação do Evernote

linux.import.discovery.kindgemini = possível exportação de atividade do Gemini

linux.import.discovery.kindhealth = possível exportação do app Saúde

linux.import.discovery.kindjournal = possível exportação do Diário da Apple

linux.import.discovery.kindkeep = possível exportação do Google Keep

linux.import.discovery.kindkeepblogger = possível exportação do Google Keep e do Blogger

linux.import.discovery.metasized = { $folder } · { $size } · { $date }

linux.import.discovery.metaunsized = { $folder } · { $date }

linux.import.discovery.mixedcaveatgemini = ZIP misto · escolher isto leva o arquivo inteiro ao seu diário para processamento de importação; o seu diário remove a cópia enviada ao terminar, a menos que manter originais esteja ativado para o Gemini.

linux.import.discovery.mixedcaveatphotosdualblogger = a análise das fotos é feita no próprio lugar, sem copiar o arquivo inteiro, e só entram as fotos memoráveis. para importar o Blogger, o arquivo inteiro vai para o seu diário para o processamento da importação, com o Google Fotos incluído, e só o Blogger entra.

linux.import.discovery.mixedcaveatphotosdualkeep = a análise das fotos é feita no próprio lugar, sem copiar o arquivo inteiro, e só entram as fotos memoráveis. para importar o Google Keep, o arquivo inteiro vai para o seu diário para o processamento da importação, com o Google Fotos incluído, e só o Google Keep entra.

linux.import.discovery.mixedcaveatphotosdualkeepblogger = a análise das fotos é feita no próprio lugar, sem copiar o arquivo inteiro, e só entram as fotos memoráveis. para importar o Google Keep e o Blogger, o arquivo inteiro vai para o seu diário para o processamento da importação, com o Google Fotos incluído, e só o Google Keep e o Blogger entram.

linux.import.discovery.mixedcaveatphotosnotesblogger = ZIP misto · se você escolher isto, o arquivo inteiro vai para o seu diário para processamento de importação, incluindo o Google Fotos. esta importação só importa o Blogger, nunca o Google Fotos, e o seu diário remove a cópia enviada ao terminar.

linux.import.discovery.mixedcaveatphotosnoteskeep = ZIP misto · se você escolher isto, o arquivo inteiro vai para o seu diário para processamento de importação, incluindo o Google Fotos. esta importação só importa o Google Keep, nunca o Google Fotos, e o seu diário remove a cópia enviada ao terminar.

linux.import.discovery.mixedcaveatphotosnoteskeepblogger = ZIP misto · se você escolher isto, o arquivo inteiro vai para o seu diário para processamento de importação, incluindo o Google Fotos. esta importação só importa o Google Keep e o Blogger, nunca o Google Fotos, e o seu diário remove a cópia enviada ao terminar.

linux.import.discovery.mixedcaveattakeout = ZIP misto · escolher isto leva o arquivo inteiro ao seu diário para processamento de importação; o seu diário remove a cópia enviada ao terminar.

linux.import.discovery.onetimeaccess = o app solstone não conseguiu abrir { $folder }. verifique as permissões da pasta ou escolha outra pasta.

linux.import.discovery.onetimecloudbody = tente outra pasta neste computador ou escolha manualmente o arquivo de exportação.

linux.import.discovery.onetimecloudheadline = o app solstone não consegue verificar { $folder }

linux.import.discovery.otherheader = verificação única · { $folder }

linux.import.discovery.othersubnote = as verificações repetidas continuam em { $repeatfolder }.

linux.import.discovery.overlaponetime = { $folder } também está sincronizando em pastas. procurar exportações aqui é separado e não altera a sincronização em pastas.

linux.import.discovery.overlaprepeat = { $folder } também está sincronizando em pastas. procurar exportações aqui é separado. desativar isto deixa a sincronização em pastas como está.

linux.import.discovery.oversizechip = grande demais

linux.import.discovery.oversizedetailsized = { $size } · este arquivo passa do limite de importação de { $limit }. se o serviço oferecer exportações menores, peça uma no lugar.

linux.import.discovery.oversizedetailunsized = este arquivo passa do limite de importação de { $limit }. se o serviço oferecer exportações menores, peça uma no lugar.

linux.import.discovery.pausedaccessbody = as sugestões anteriores ficaram ocultas. restaure o acesso ou escolha outra pasta para retomar a verificação.

linux.import.discovery.pausedaccessheadline = verificação em pausa · o app solstone não consegue acessar { $folder }

linux.import.discovery.pausedcloudbody = tente outra pasta neste computador ou escolha manualmente o arquivo de exportação de { $folder }.

linux.import.discovery.pausedcloudheadline = verificação em pausa · o app solstone não consegue verificar { $folder }

linux.import.discovery.reasonblogger = a lista do ZIP corresponde a uma exportação do Blogger.

linux.import.discovery.reasonchat = a lista do ZIP inclui conversations.json. o seu diário descobre se é ChatGPT ou Claude.

linux.import.discovery.reasonenex = arquivo .enex.

linux.import.discovery.reasongemini = a lista do ZIP corresponde a uma exportação de atividade do Gemini.

linux.import.discovery.reasonhealth = a lista do ZIP corresponde a uma exportação do app Saúde.

linux.import.discovery.reasonjournalfolder = a pasta corresponde à estrutura de uma exportação do Diário da Apple.

linux.import.discovery.reasonjournalzip = a lista do ZIP corresponde a uma exportação do Diário da Apple.

linux.import.discovery.reasonkeep = a lista do ZIP corresponde a uma exportação do Google Keep.

linux.import.discovery.reasonkeepblogger = a lista do ZIP corresponde ao Google Keep e ao Blogger.

linux.import.discovery.reasonmixedblogger = a lista do ZIP corresponde ao Blogger junto com outros arquivos.

linux.import.discovery.reasonmixedgemini = a lista do ZIP corresponde à atividade do Gemini junto com outros arquivos.

linux.import.discovery.reasonmixedkeep = a lista do ZIP corresponde ao Google Keep junto com outros arquivos.

linux.import.discovery.reasonmixedkeepblogger = a lista do ZIP corresponde ao Google Keep e ao Blogger junto com outros arquivos.

linux.import.discovery.reasonphotosblogger = a lista do ZIP corresponde ao Google Fotos e ao Blogger.

linux.import.discovery.reasonphotoskeep = a lista do ZIP corresponde ao Google Fotos e ao Google Keep.

linux.import.discovery.reasonphotoskeepblogger = a lista do ZIP corresponde ao Google Fotos, ao Google Keep e ao Blogger.

linux.import.discovery.repeatactiveidle = verificando { $folder } automaticamente

linux.import.discovery.repeatmeta = última verificação { $when }

linux.import.discovery.repeatmetapartial = última verificação { $when } · alguns itens ignorados

linux.import.discovery.repeatoptinempty = se você pediu uma exportação que ainda não chegou, o app solstone pode verificar { $folder } de novo quando iniciar, quando este computador despertar, quando você abrir a importação e aproximadamente a cada 15 minutos enquanto o app estiver em execução. as verificações repetidas também inspecionam as listas de arquivos dentro dos arquivos ZIP locais aqui, e mostram uma contagem na importação quando uma nova exportação chega.

linux.import.discovery.repeatoptinenable = continuar verificando { $folder }

linux.import.discovery.repeatoptinheading = continuar verificando { $folder }?

linux.import.discovery.repeatoptinmatches = o app solstone pode verificar { $folder } de novo quando iniciar, quando este computador despertar, quando você abrir a importação e aproximadamente a cada 15 minutos enquanto o app estiver em execução. as verificações repetidas também inspecionam as listas de arquivos dentro dos arquivos ZIP locais aqui. os resultados desta verificação permanecem como estão; só exportações novas que chegarem depois mostram uma contagem na importação.

linux.import.discovery.repeatoptinnotnow = agora não

linux.import.discovery.scopedefault = verifique { $folder } em busca de exportações que o seu diário pode importar. a verificação lê nomes de arquivo e as listas de arquivos dentro dos arquivos ZIP locais ali, inclusive arquivos ZIP sem relação; o conteúdo das entradas permanece fechado, e nada vai para o seu diário até você escolher um item.

linux.import.discovery.scopemanual = escolha uma pasta local para procurar exportações que o seu diário pode importar. a verificação lê nomes de arquivo e as listas de arquivos dentro dos arquivos ZIP locais ali, inclusive arquivos ZIP sem relação; o conteúdo das entradas permanece fechado, e nada vai para o seu diário até você escolher um item.

linux.import.discovery.skippedbody = o app solstone ignora espaços reservados na nuvem para que nada seja baixado por conta própria, além de downloads em andamento, links, itens ocultos, arquivos ZIP criptografados ou ilegíveis, arquivos compactados além do limite de listagem, e os itens restantes se uma pasta muito grande atingir o limite da verificação.

linux.import.discovery.skippedcounted = { $count ->
    [one] { $count } item em { $folder } não pôde ser verificado e foi ignorado.
    [many] { $count } de itens em { $folder } não puderam ser verificados e foram ignorados.
   *[other] { $count } itens em { $folder } não puderam ser verificados e foram ignorados.
}

linux.import.discovery.skippedlimit = alguns itens em { $folder } não puderam ser verificados.

linux.import.discovery.skippedtoggle = por que alguns itens foram ignorados

linux.import.discovery.splitgap = { $count ->
    [one] a parte { $missing } não está aqui, e o número total de partes não é conhecido. o app solstone não junta as partes automaticamente.
    [many] as partes { $missing } não estão aqui, e o número total de partes não é conhecido. o app solstone não junta as partes automaticamente.
   *[other] as partes { $missing } não estão aqui, e o número total de partes não é conhecido. o app solstone não junta as partes automaticamente.
}

linux.import.discovery.splitguidance = para importar sem problemas, peça uma exportação menor do Google Takeout só com o produto que você quer.

linux.import.discovery.splitheading = { $count ->
    [one] possível exportação dividida · { $count } parte encontrada
    [many] possível exportação dividida · { $count } de partes encontradas
   *[other] possível exportação dividida · { $count } partes encontradas
}

linux.import.discovery.splitunknown = { $count ->
    [one] só a parte { $parts } está aqui, e o número total de partes não é conhecido. o app solstone não junta as partes automaticamente.
    [many] só as partes { $parts } estão aqui, e o número total de partes não é conhecido. o app solstone não junta as partes automaticamente.
   *[other] só as partes { $parts } estão aqui, e o número total de partes não é conhecido. o app solstone não junta as partes automaticamente.
}

linux.import.discovery.stopped = parou de verificar { $folder } e limpou as sugestões e dispensas salvas. as importações que você já escolheu não são afetadas.

linux.import.discovery.switchbody = a verificação de { $oldfolder } vai parar, e as dispensas salvas serão limpas. as importações que você já escolheu não são afetadas.

linux.import.discovery.switchconfirm = trocar de pasta

linux.import.discovery.switchheading = trocar as verificações repetidas para { $newfolder }?

linux.import.discovery.switchkeep = manter { $oldfolder }

linux.import.discovery.xdghome = nenhuma pasta Downloads separada está definida neste computador. o app solstone não vai verificar a sua pasta pessoal inteira; escolha uma pasta específica.

linux.import.expired = expirada

linux.import.explanation = adiciona qualquer arquivo que você escolha aqui ou solte nesta janela. o seu diário descobre o que ele é.

linux.import.explanationnodrop = adiciona qualquer arquivo que você escolha aqui. o seu diário descobre o que ele é.

linux.import.filekind = o seu diário não pode receber este tipo de arquivo

linux.import.filemissing = a cópia neste dispositivo não foi encontrada

linux.import.filenotread = não foi possível ler isto. adicione de novo

linux.import.filetoolarge = é maior do que o seu diário recebe

linux.import.fileunreadable = a cópia neste dispositivo não pôde mais ser lida. remova e escolha o arquivo de novo.

linux.import.held = não vai para o seu diário agora. cada um diz o motivo.

linux.import.integritymismatch = o arquivo não chegou intacto. tente enviar de novo.

linux.import.inyourjournalrel = chegou ao seu diário · { $when }

linux.import.journalrefusal = o seu diário não conseguiu aceitar isto.

linux.import.moreimports = mais importações

linux.import.moreimportssub = guias, opções e histórico de importação no seu diário

linux.import.namedrefusal = { $name }: { $reason }

linux.import.noroom = não há espaço suficiente neste dispositivo

linux.import.nospacejournal = não há espaço suficiente para este arquivo de { $total } agora. libere espaço onde o seu diário fica ou cancele as importações não concluídas e tente novamente.

linux.import.nothingwassaved = nada foi salvo neste dispositivo.

linux.import.nothingyet = nada ainda.

linux.import.pairagain = o seu diário parou de aceitar este dispositivo. as importações aguardam aqui até você parear de novo.

linux.import.paused = em pausa

linux.import.pauseddetail = em pausa em { $sent } de { $total }. retoma daqui quando o seu diário estiver pronto.

linux.import.progressof = { $sent } de { $total }

linux.import.progresspercent = { $sent } de { $total } ({ $percent }%)

linux.import.readytoreview = pronta para revisar

linux.import.recent.arrived.plain.a11y = { $name }, chegou ao seu diário, { $when }.

linux.import.recent.complete = importação concluída

linux.import.recent.complete.a11y = { $name }, importação concluída, { $when }. abra no seu diário.

linux.import.recent.complete.plain.a11y = { $name }, importação concluída, { $when }.

linux.import.recent.complete.rel = importação concluída · { $when }

linux.import.recent.failed = importação falhou

linux.import.recent.failed.a11y = { $name }, importação falhou, { $when }. abra no seu diário.

linux.import.recent.failed.plain.a11y = { $name }, importação falhou, { $when }.

linux.import.recent.failed.rel = importação falhou · { $when }

linux.import.recentrow.a11y = { $name }, chegou ao seu diário, { $when }. abra no seu diário.

linux.import.remove.a11y = remover { $name }

linux.import.removeerror = não foi possível remover isto. tente novamente.

linux.import.removereadytoreview = isto remove a cópia neste dispositivo. a cópia que aguarda no seu diário continua lá até você descartá-la ou ela expirar.

linux.import.resumingfrom = retomando a partir de { $sent } de { $total }

linux.import.reviewdetail = salvo no seu diário. veja a prévia e confirme para começar.

linux.import.reviewdetailhour = salvo no seu diário. revise em até uma hora, antes que o seu diário remova a cópia que aguarda.

linux.import.reviewexpireddetail = a cópia que aguardava no seu diário expirou. este dispositivo ainda tem o arquivo.

linux.import.reviewinjournal = revisar no seu diário

linux.import.reviewinjournal.a11y = revisar { $name } no seu diário

linux.import.saved = salvos neste dispositivo: { $count }

linux.import.saving = salvando neste dispositivo: { $saved } de { $total }

linux.import.sendagain = enviar de novo para revisão

linux.import.sendagain.a11y = enviar { $name } de novo para revisão

linux.import.sending = enviando

linux.import.sendingellipsis = enviando para o seu diário…

linux.import.sendingtojournal = enviando para o seu diário.

linux.import.sizebytes = { $size } B

linux.import.sizegb = { $size } GB

linux.import.sizekb = { $size } KB

linux.import.sizemb = { $size } MB

linux.import.stageddays = { $count ->
    [one] { $display } dia pronto para revisar no seu diário.
    [many] { $display } de dias prontos para revisar no seu diário.
   *[other] { $display } dias prontos para revisar no seu diário.
}

linux.import.stagedfallback = pronta para revisar no seu diário.

linux.import.stagedfile = { $file } está pronto para revisar no seu diário.

linux.import.stagedthoughts = { $count ->
    [one] { $display } pensamento pronto para revisar no seu diário.
    [many] { $display } de pensamentos prontos para revisar no seu diário.
   *[other] { $display } pensamentos prontos para revisar no seu diário.
}

linux.import.stagedthoughtsdays = { $thoughts ->
    [one] { $thoughtsDisplay } pensamento ao longo de { $days ->
        [one] { $daysDisplay } dia
        [many] { $daysDisplay } de dias
       *[other] { $daysDisplay } dias
    } pronto para revisar no seu diário.
    [many] { $thoughtsDisplay } de pensamentos ao longo de { $days ->
        [one] { $daysDisplay } dia
        [many] { $daysDisplay } de dias
       *[other] { $daysDisplay } dias
    } prontos para revisar no seu diário.
   *[other] { $thoughtsDisplay } pensamentos ao longo de { $days ->
        [one] { $daysDisplay } dia
        [many] { $daysDisplay } de dias
       *[other] { $daysDisplay } dias
    } prontos para revisar no seu diário.
}

linux.import.statusneedsyou = importações precisam de você

linux.import.statusneedsyousub = abra a importação para ver o motivo.

linux.import.statusreadytoreview = { $count ->
    [one] { $display } importação pronta para revisar
    [many] { $display } de importações prontas para revisar
   *[other] { $display } importações prontas para revisar
}

linux.import.statusreadytoreviewsub = abra a importação para revisar e começar.

linux.import.statusrow.a11y = importação, { $detail }.

linux.import.steperror = esta etapa não pôde terminar. tente novamente.

linux.import.storeerror = não foi possível ler as importações neste computador. nada foi removido.

linux.import.tile.a11y = importação, { $state }. { $detail }.

linux.import.tilediscovery = { $count ->
    [one] { $count } possível exportação
    [many] { $count } de possíveis exportações
   *[other] { $count } possíveis exportações
}

linux.import.tilediscoverya11y = { $count ->
    [one] importação, { $count } possível exportação
    [many] importação, { $count } de possíveis exportações
   *[other] importação, { $count } possíveis exportações
}

linux.import.trynow.a11y = tentar { $name } agora

linux.import.uploadexpired = o seu diário não tem mais esta importação não concluída. tente novamente para recomeçar.

linux.import.waitforjournal = as importações aguardam neste dispositivo até você conectar um diário.

linux.import.waitformark = as importações aguardam até você confirmar a marca do seu diário.

linux.import.waitforupdate = as importações aguardam até o seu diário estar atualizado.

linux.import.waiting = aguardando

linux.import.waitingdetail = aguardando ir para o seu diário

linux.import.waitingforjournal = aguardando envio ao seu diário.

linux.import.waitingforjournalshort = aguardando o seu diário

linux.import.waitingforyourreview = aguardando sua revisão

linux.import.waitingreconnect = aguardando o seu diário reconectar.

linux.journalmark.journal = diário: { $value1 }·{ $value2 }

linux.journalmark.journaljournal = diário: o seu diário

linux.journalmark.journalnotpaired = diário: não pareado

linux.journalmark.journalsmarkunavailableright = marca do seu diário: indisponível agora

linux.journalmark.markwordsyougavedon = as palavras da marca que você informou não correspondem à marca do diário, então este computador não está pareado. verifique as palavras, pegue um link de pareamento novo no seu diário e pareie de novo.

linux.journalmark.markwordsyougavedon2 = as palavras da marca que você informou não correspondem à marca do diário.

linux.journalmark.notchangedcurrentpairingstays = sem alteração. o seu pareamento atual continua em uso. nada do que este computador guardou foi para aquele diário por este link.

linux.journalmark.notpairedgetfreshpairing = não pareado. pegue um link de pareamento novo no seu diário e pareie este computador.

linux.journalmark.pairingcancelledcurrentpairingstays = pareamento cancelado. o seu pareamento atual continua em uso.

linux.journalmark.pairingcancelledgetfreshpairing = pareamento cancelado. pegue um link de pareamento novo no seu diário e pareie de novo quando quiser.

linux.journalmark.pastepairinglinkfromjournal = cole o link de pareamento do seu diário e pressione enter:{ $ws1 }

linux.journalmark.setupfailedpairinglinkwas = a configuração inicial falhou: o link de pareamento não era válido.

linux.journalmark.yousaidthismarkdoesn = você disse que esta marca não corresponde à que o seu diário mostra, então este computador não está pareado. você pode ter colado o link errado, ou algo não está certo. pegue um link de pareamento novo no seu diário e pareie de novo, ou envie um e-mail para { $literal1 } e vamos ajudar.

linux.metadata.autostartcomment = o app solstone recebe o que você compartilha com ele, e tudo vai para o seu diário

linux.metadata.autostartname = app solstone

linux.metadata.gnomedescription = auxiliar de atividade da área de trabalho para { $command }

linux.metadata.gnomename = auxiliar de atividade do solstone

linux.metadata.kwindescription = auxiliar de atividade do KWin para { $command }

linux.metadata.kwinname = auxiliar de atividade do solstone

linux.metadata.name = solstone

linux.metadata.packagedescription = o app solstone para linux. ele recebe a tela e o áudio que você compartilha com ele, e tudo vai para o seu diário.

linux.metadata.packagesummary = o app solstone para linux: o que você compartilha vai para o seu diário

linux.metadata.service = app solstone para linux

linux.notification.copied = copiado

linux.notification.screenelementsmissing = a recepção da tela não pode iniciar: falta { $elements } em { $literal1 }. instale os plugins { $literal2 }, good e base de { $literal1 } com o gerenciador de pacotes e depois escolha tentar novamente na página da tela.

linux.notification.screenelementsmissingx11 = a recepção da tela não pode iniciar: falta { $elements } em { $literal1 }. instale os plugins good e base de { $literal1 } com o gerenciador de pacotes e depois escolha tentar novamente na página da tela.

linux.pair.abandon = recomeçar o pareamento?

linux.pair.abandonbody = recomeçar limpa este pareamento não concluído aqui. você vai precisar de um link novo do seu diário.

linux.pair.alreadypaired = este computador já está pareado. o seu pareamento atual não mudou.

linux.pair.cancel = cancelar

linux.pair.checking = verificando a conexão…

linux.pair.cleared = o pareamento não concluído neste computador foi limpo. pegue um link de pareamento novo no seu diário.

linux.pair.compare = compare as duas imagens, as cores e os ângulos delas e as duas palavras com a marca na página de rede do seu diário.

linux.pair.connected = conectado ao seu diário

linux.pair.continue = continuar

linux.pair.details = marca completa

linux.pair.disconnect = desconectar este computador

linux.pair.disconnectbody = o que já chegou ao seu diário permanece lá. nada mais deste computador vai para o seu diário, e o que ainda aguarda vai para o diário que você parear em seguida. o seu diário pode continuar listando este computador até você removê-lo lá.

linux.pair.disconnectfailed = não foi possível terminar de desconectar este computador. reinicie o app solstone e verifique o seu pareamento.

linux.pair.disconnectfirst = este computador já está pareado. desconecte este computador antes de parear um diário novo. o seu pareamento atual não mudou.

linux.pair.disconnecttitle = desconectar este computador?

linux.pair.ended = este pareamento terminou

linux.pair.endedbody = este dispositivo precisa de um pareamento novo para conectar ao seu diário.

linux.pair.incompatible = este computador já tem um pareamento salvo que não pode ser substituído aqui. o seu pareamento atual não mudou.

linux.pair.incomplete = a marca precisa das duas cores, das imagens e dos ângulos, e depois das duas palavras.

linux.pair.insecurerelay = este link usa um endereço de retransmissor sem HTTPS. obtenha um novo link de pareamento no seu diário.

linux.pair.intact = o seu pareamento atual não mudou.

linux.pair.interrupted = o pareamento parou antes de você poder verificar a marca. abra um link novo do seu diário.

linux.pair.invalid = este link de pareamento não vai funcionar. pegue um novo no seu diário.

linux.pair.keep = manter esta tentativa

linux.pair.keeppaired = manter pareado

linux.pair.link = usar um link novo

linux.pair.local = parear com o diário neste computador?

linux.pair.localcheck = verifique a marca na página de rede do seu diário antes de parear.

linux.pair.localfail = não foi possível verificar o diário neste computador. abra o seu diário no mesmo login deste computador e tente novamente.

linux.pair.localmismatch = o diário neste computador não corresponde ao link de pareamento. comece de novo a partir do seu diário.

linux.pair.mismatch = as marcas não correspondem. pegue um link de pareamento novo no seu diário.

linux.pair.nothingtoclear = não há pareamento não concluído para limpar.

linux.pair.onemorestepcheckyourjournalsmarkyourjournal = mais um passo: verifique a marca do seu diário.{ $ws1 }{ $ws2 }marca do seu diário: { $spoken }{ $ws1 }{ $ws1 }o seu diário mostra esta mesma marca na página de rede. ela deve corresponder, exatamente.{ $ws1 }isto corresponde ao seu diário? digite { $literal3 } ou { $literal4 }:{ $ws1 }

linux.pair.onemorestepcheckyourjournalsmarkyourjournal2 = mais um passo: verifique a marca do seu diário.{ $ws1 }{ $ws2 }marca do seu diário: indisponível agora{ $ws1 }{ $ws1 }não foi possível verificar.{ $ws1 }este computador não conseguiu descobrir a marca do seu diário, então não há o que comparar. { $literal3 } só se você tiver certeza de que o link veio do seu diário.{ $ws1 }digite { $literal3 } para parear mesmo assim, ou { $literal4 } para parar:{ $ws1 }

linux.pair.pairingcancellednothingthiscomputerhaskeptwen = pareamento cancelado. nada do que este computador guardou foi para aquele diário por este link. pegue um link de pareamento novo no seu diário e execute a configuração inicial de novo quando quiser.

linux.pair.pending = o seu progresso está neste dispositivo. tente novamente para terminar o pareamento.

linux.pair.restart = recomeçar o pareamento

linux.pair.retained = o seu pareamento ainda está neste dispositivo. verifique se o seu diário está em execução e tente novamente.

linux.pair.stopapp = pare o app solstone antes de executar este comando e inicie-o de novo depois.

linux.pair.storage = não foi possível ler ou salvar os detalhes do pareamento neste computador.

linux.pair.terminal = digite a marca completa da página de rede do seu diário. você pode digitar só as palavras e os números em ordem, com espaços entre eles.

linux.pair.themarkwordsyougavedontmatchthejournalsma = as palavras da marca que você informou não correspondem à marca do diário, então este computador não está pareado, e nada do que ele guardou foi para aquele diário por este link. verifique as palavras, pegue um link de pareamento novo no seu diário e execute a configuração inicial de novo.

linux.pair.thiscomputercouldntworkoutthejournalsmarks = este computador não conseguiu descobrir a marca do diário, então as palavras que você informou não podem ser comparadas. este computador não está pareado, e nada do que ele guardou foi para aquele diário por este link. pegue um link de pareamento novo no seu diário e execute a configuração inicial em um terminal para decidir por conta própria.

linux.pair.thiscomputercouldntworkoutthejournalsmarks2 = este computador não conseguiu descobrir a marca do diário, então as palavras que você informou não podem ser comparadas. aguardando você confirmar a marca do seu diário. nada do que aguarda vai para o seu diário até você fazer isso. execute { $literal1 } em um terminal para decidir por conta própria.

linux.pair.unfinished = pareamento não confirmado

linux.pair.unknown = não foi possível verificar a conexão

linux.pair.unreadable = não foi possível mostrar a marca do seu diário. tente novamente antes de parear.

linux.pair.whenyourereadyrunsolstonelinuxconfirm = quando quiser, execute: { $literal1 }

linux.pair.yousaidthismarkdoesntmatchtheoneyourjourna = você disse que esta marca não corresponde à que o seu diário mostra, então este computador não está pareado, e nada do que ele guardou foi para aquele diário por este link. você pode ter colado o link errado, ou algo não está certo. pegue um link de pareamento novo no seu diário e execute a configuração inicial de novo, ou envie um e-mail para { $literal1 } e vamos ajudar.

linux.panel.couldnotreachthedesktoptocheckwhatitneeds = não foi possível alcançar a área de trabalho para verificar do que ela precisa

linux.panel.couldnotreachthesolstoneappx = não foi possível alcançar o app solstone: { $reason }

linux.panel.couldnotreachthisdesktoptofindoutwhatitnee = não foi possível alcançar esta área de trabalho para descobrir do que ela precisa.

linux.panel.donethepaneliconisinyourpanelnow = pronto. o ícone do painel está no seu painel agora.

linux.panel.dontaskagain = não perguntar de novo

linux.panel.erroractivityhelperassetsdirectorynotfound = erro: diretório dos recursos do auxiliar de atividade não encontrado

linux.panel.errorfailedtocopygnomeactivityhelperx = erro: falha ao copiar o auxiliar de atividade { $literal1 }: { $err }

linux.panel.errorfailedtocopykwinactivityhelperx = erro: falha ao copiar o auxiliar de atividade { $literal1 }: { $err }

linux.panel.errornoactivityhelperassetsfoundinx = erro: nenhum recurso do auxiliar de atividade encontrado em { $source }

linux.panel.gnomegaveananswerwedonotknowx = { $literal1 } deu uma resposta que não conhecemos: { $other }

linux.panel.gnomeinstalledtheextensionbutcouldnotturnit = { $literal1 } instalou a extensão, mas não conseguiu ativá-la

linux.panel.gnomeissetnottoloadextensionssothepanelico = { $literal1 } está definido para não carregar extensões, então o ícone do painel não pode voltar por aqui

linux.panel.gnomeneedsoneextensionbeforethepaneliconcan = { $literal1 } precisa de uma extensão antes que o ícone do painel possa aparecer. esse ícone é onde ficam pausar e retomar.

linux.panel.gnometooktheextensionbutthepaneliconhasnot = { $literal1 } recebeu a extensão, mas o ícone do painel não apareceu. execute { $literal2 } doctor para ver até onde ela chegou.

linux.panel.gnometooktheextensionbutthepaneliconhasnot2 = { $literal1 } recebeu a extensão, mas o ícone do painel ainda não apareceu. espere um momento e depois execute: { $literal2 } doctor

linux.panel.gnomewillaskyoutoconfirmacceptittoaddthep = { $literal1 } vai pedir a sua confirmação. aceite para adicionar a extensão do ícone do painel.

linux.panel.gnomewouldnotturntheextensionon = { $literal1 } não ativou a extensão

linux.panel.installedactivityhelperassetstouserdatadirect = recursos do auxiliar de atividade instalados nos diretórios de dados do usuário.

linux.panel.logoutandbackinthenrunthisagain = saia da sessão e entre de novo, depois execute isto outra vez.

linux.panel.nochangeyoucanrunthisagainanytime = sem alteração. você pode executar isto de novo quando quiser.

linux.panel.noinstalledappindicatorextensiontoturnon = nenhuma extensão appindicator instalada para ativar

linux.panel.noteyoumustexplicitlyenabletheextensionorscr = nota: você precisa ativar explicitamente a extensão ou o script na sua sessão da área de trabalho.

linux.panel.nothingherecansetupapanelicononthisdesktop = nada aqui consegue configurar um ícone de painel nesta área de trabalho.

linux.panel.nothingtodo = nada a fazer.

linux.panel.nothingtosetuphere = nada para configurar aqui.

linux.panel.notnow = agora não

linux.panel.notrunning = o app solstone não está em execução, então não há o que pausar ou retomar.

linux.panel.pausedrunsolstonelinuxresumewhenyouwantitba = em pausa. execute { $literal1 } resume quando quiser retomar.

linux.panel.setitup = configurar

linux.panel.solstoneapp = app solstone

linux.panel.thedownloadedextensioncouldnotbeunpacked = não foi possível descompactar a extensão baixada

linux.panel.theextensioncouldnotbedownloadedcheckthenetw = não foi possível baixar a extensão; verifique a conexão de rede

linux.panel.thegnomeextensionisalreadyonifthepanelicon = a extensão { $literal1 } já está ativada. se o ícone do painel ainda não aparecer, saia da sessão e entre de novo.

linux.panel.thegnomeextensionisinstalledbutturnedoffturn = a extensão { $literal1 } está instalada, mas desativada. ativando agora.

linux.panel.thepaneliconextensionisinstalledbutgnomehas = a extensão do ícone do painel está instalada, mas { $literal1 } ainda não a carregou.

linux.panel.thepaneliconextensionisinstalledlogoutandba = a extensão do ícone do painel está instalada. saia da sessão e entre de novo, depois execute { $literal1 } outra vez.

linux.panel.thepaneliconisalreadyavailableonthisdesktop = o ícone do painel já está disponível nesta área de trabalho.

linux.panel.thepaneliconisnotsetupx = o ícone do painel não está configurado: { $reason }

linux.panel.thepaneliconisreadypauseandresumeareinthe = o ícone do painel está pronto. pausar e retomar estão no painel agora.

linux.panel.thesolstoneappisnotrunningsothereisnothing = o app solstone não está em execução, então não há o que pausar ou retomar.

linux.panel.thisdesktopdoesnotallowextensionstobeinstall = esta área de trabalho não permite instalar extensões

linux.panelicon.resumed = retomado.

linux.pill.syncinglinger = sincronizando

linux.pill.waitingunconfirmed = aguardando sincronizar

linux.screenshots.bringcount = { $count ->
    [one] importar { $formatted } captura de tela
    [many] importar { $formatted } de capturas de tela
   *[other] importar { $formatted } capturas de tela
}

linux.screenshots.missinggeneric = a pasta de capturas de tela não está mais neste computador.

linux.screenshots.refusedcount = { $count ->
    [one] { $formatted } captura de tela não pode entrar, então ela fica na pasta.
    [many] { $formatted } de capturas de tela não podem entrar, então elas ficam na pasta.
   *[other] { $formatted } capturas de tela não podem entrar, então elas ficam na pasta.
}

linux.screenshots.total = { $count ->
    [one] { $formatted } captura de tela
    [many] { $formatted } de capturas de tela
   *[other] { $formatted } capturas de tela
}

linux.screenshots.unreadable = não é possível ler { $folder }.

linux.screenshots.unreadablecount = { $count ->
    [one] não foi possível ler { $formatted } captura de tela.
    [many] não foi possível ler { $formatted } de capturas de tela.
   *[other] não foi possível ler { $formatted } capturas de tela.
}

linux.screenshots.unreadablegeneric = não é possível ler a pasta de capturas de tela.

linux.service.currentexecutablehasnoparentdirectory = o executável atual não tem diretório pai

linux.service.errorremovingxx = Erro ao remover { $value1 }: { $error }

linux.service.errorwritingservicefilesx = Erro ao gravar os arquivos de serviço: { $error }

linux.service.homeisnotsetcannotlocateuserservicefiles = HOME não está definido; não é possível localizar os arquivos de serviço do usuário

linux.service.invalidservicepid = PID de serviço inválido

linux.service.loginstartunchanged = não foi possível mudar a opção abrir ao entrar.

linux.service.removed = Removido { $value1 }

linux.service.servicepidunavailable = PID de serviço indisponível

linux.service.servicerestartfailedx = Falha ao reiniciar o serviço: { $error }

linux.service.systemctlcouldnotrestartsolstonelinuxservicex = o systemctl não conseguiu reiniciar { $literal1 }.service:{ $ws2 }{ $value1 }

linux.service.systemctlnotfound = systemctl não encontrado

linux.service.systemctlstopfailed = systemctl stop falhou

linux.service.warningcouldnotremoveerror = Aviso: não foi possível remover { $value1 }: { $error }

linux.service.warningcouldnotremoveeverybrowserregistration = Aviso: não foi possível remover todos os registros de navegador: { $error }

linux.service.warningcouldnotwriteeverybrowserregistrationx = Aviso: não foi possível gravar todos os registros de navegador: { $error }

linux.service.warningsystemctlenablenowfailedrunsystemctlus = Aviso: systemctl enable --now falhou; execute '{ $literal1 }' para inspecionar o erro

linux.service.warningsystemctlenablenowfailedxrunsystemctl = Aviso: systemctl enable --now falhou: { $error }; execute '{ $literal1 }' depois que o systemd estiver disponível

linux.service.warningsystemctlstartfailedrunsystemctluserst = Aviso: systemctl start falhou; execute '{ $literal1 }' para inspecionar o erro

linux.service.warningsystemctlstartfailedxrunsystemctluser = Aviso: systemctl start falhou: { $error }; execute '{ $literal1 }' depois que o systemd estiver disponível

linux.service.warningsystemctlxfailedrunsystemctluserxtoi = Aviso: systemctl { $operation } falhou; execute '{ $literal1 } { $operation }' para inspecionar o erro

linux.service.warningsystemctlxfailedxrunsystemctluserxaf = Aviso: systemctl { $operation } falhou: { $error }; execute '{ $literal1 } { $operation }' depois que o systemd estiver disponível

linux.service.wrotex = Gravado { $value1 }

linux.shared.cli.versionlastknown = { $value1 } (última conhecida)

linux.shared.copy.connected = conectado

linux.shared.copy.status = estado

linux.shared.copy.yourjournalshowsthissamemarkinitsnetworkapp = o seu diário mostra esta mesma marca na página de rede. ela deve corresponder, exatamente.

linux.shared.health.unknown = desconhecido

linux.shared.pair.confirmcantaskyouaboutyourjournalsmarkhere = confirm não consegue perguntar sobre a marca do seu diário aqui. execute em um terminal, ou informe as duas palavras da marca com --mark "palavra palavra".

linux.shared.pair.couldntverify = não foi possível verificar.

linux.shared.pair.doesthismatchyourjournaltypeyesorno = isto corresponde ao seu diário? digite { $literal1 } ou { $literal2 }:{ $ws3 }

linux.shared.pair.givethetwowordsofyourjournalsmarklikemark = informe as duas palavras da marca do seu diário, como { $literal1 }.

linux.shared.pair.notpaired = não pareado.

linux.shared.pair.setupcantaskyouaboutyourjournalsmarkherer = setup não consegue perguntar sobre a marca do seu diário aqui. execute em um terminal, ou informe as duas palavras da marca com --mark "palavra palavra".

linux.shared.pair.thetwowordsofthemarkyourjournalsnetworkapp = as duas palavras da marca que a página de rede do seu diário mostra. necessárias quando não há um terminal para perguntar a você.

linux.shared.pair.typecontinuetopairanywayorcanceltostop = digite { $literal1 } para parear mesmo assim, ou { $literal2 } para parar:{ $ws3 }

linux.shared.pair.waitingforyoutoconfirmyourjournalsmarknothi = aguardando você confirmar a marca do seu diário. nada do que aguarda vai para o seu diário até você fazer isso.

linux.shared.pair.yourjournalsmarkisalreadyconfirmednothingto = a marca do seu diário já está confirmada. nada a fazer.

linux.shared.tray.offline = offline

linux.sharedsources.also = também em

linux.sharedsources.cli = Obsidian: { $state }

linux.sharedsources.many = de { $count } outros dispositivos

linux.sharedsources.one = de outro dispositivo

linux.sharedsources.pair = { $first } · { $second }

linux.shell.activitystillon = a atividade na tela continua ativada.

linux.shell.afternoon = boa tarde

linux.shell.amountsince = { $total }, desde { $date }

linux.shell.attention = precisa de atenção

linux.shell.browserroomfull = sem espaço para mais páginas do navegador agora.

linux.shell.browserunavailable = as páginas do navegador não podem iniciar agora.

linux.shell.checking = verificando…

linux.shell.evening = boa noite

linux.shell.hourcount = { $count ->
    [one] { $display } hora
    [many] { $display } de horas
   *[other] { $display } horas
}

linux.shell.hoursago = { $count ->
    [one] há { $display } hora
    [many] há { $display } de horas
   *[other] há { $display } horas
}

linux.shell.intakeunreadable = não foi possível ler o registro de quanto foi recebido.

linux.shell.itemcount = { $count ->
    [one] { $display } item
    [many] { $display } de itens
   *[other] { $display } itens
}

linux.shell.lessthanminute = menos de um minuto

linux.shell.lessthanminuteleft = em pausa, falta menos de um minuto

linux.shell.minutecount = { $count ->
    [one] { $display } minuto
    [many] { $display } de minutos
   *[other] { $display } minutos
}

linux.shell.minutesago = há { $minutes } min

linux.shell.month.april = abril

linux.shell.month.august = agosto

linux.shell.month.december = dezembro

linux.shell.month.february = fevereiro

linux.shell.month.january = janeiro

linux.shell.month.july = julho

linux.shell.month.june = junho

linux.shell.month.march = março

linux.shell.month.may = maio

linux.shell.month.november = novembro

linux.shell.month.october = outubro

linux.shell.month.september = setembro

linux.shell.monthday = { $day } de { $month }

linux.shell.monthdayyear = { $day } de { $month } de { $year }

linux.shell.morning = bom dia

linux.shell.notecount = { $count ->
    [one] { $display } nota
    [many] { $display } de notas
   *[other] { $display } notas
}

linux.shell.pagecount = { $count ->
    [one] { $display } página
    [many] { $display } de páginas
   *[other] { $display } páginas
}

linux.shell.readytosetup = pronto para configurar

linux.shell.screenactivityfailed = não foi possível salvar a atividade da área de trabalho.

linux.shell.screenmissingplugin = falta um plugin { $literal1 }.

linux.shell.screensharingnotallowed = o compartilhamento de tela não foi permitido.

linux.shell.screenshotcount = { $count ->
    [one] { $display } captura de tela
    [many] { $display } de capturas de tela
   *[other] { $display } capturas de tela
}

linux.shell.screenstartfailed = a recepção da tela não pôde iniciar.

linux.shell.settingup = configurando

linux.shell.terminalrestarting = a recepção do terminal não conseguiu continuar em execução.

linux.shell.terminaltmuxmissing = { $literal1 } não foi encontrado.

linux.shell.terminalunavailable = as sessões de terminal não podem iniciar agora.

linux.shell.terminalwaitinglegacy = o solstone for { $literal1 } ainda está instalado.

linux.shell.tileneedsattention = { $source } precisa de atenção

linux.shell.untilresume = em pausa até você retomar

linux.shell.withactivity = com atividade

linux.shell.withaudio = com áudio

linux.shell.withaudioactivity = com áudio e atividade

linux.shell.yesterday = ontem

linux.state.stoppedbyanerrorrestarting = parado por um erro, reiniciando

linux.state.terminalisoff = terminal desativado

linux.state.tmuxnotfound = { $literal1 } não encontrado

linux.state.waitingsolstonefortmuxisstillinstalled = aguardando: o solstone for { $literal1 } ainda está instalado. ative o terminal no app, ou execute `{ $literal2 } terminal on`, para transferi-lo

linux.status.browsernobrowserconnected = navegador: nenhum navegador conectado

linux.status.browserthesolstoneappisnotrunning = navegador: o app solstone não está em execução

linux.status.pausedsononewpagesaretaken = { $ws1 }em pausa, então nenhuma página nova é recebida

linux.status.theroomforbrowserpagesonthis = { $ws1 }o espaço para páginas do navegador neste computador está cheio, então nenhuma página nova é recebida até que algumas vão para o seu diário

linux.sync.checkingjournal = verificando o diário...

linux.sync.checkingx = verificando { $day }...

linux.sync.probefailednextinxs = { $count ->
    [one] a sondagem falhou, a próxima em { $count } segundo
    [many] a sondagem falhou, a próxima em { $count } de segundos
   *[other] a sondagem falhou, a próxima em { $count } segundos
}

linux.sync.probingjournal = sondando o diário...

linux.sync.syncing = sincronizando...

linux.sync.uploadingx = enviando { $segment-key }

linux.sync.xsuntilprobe = { $count ->
    [one] { $count } segundo até a sondagem
    [many] { $count } de segundos até a sondagem
   *[other] { $count } segundos até a sondagem
}

linux.synchealth.ifyourecentlyresetjournal = se você redefiniu o seu diário há pouco, pareie este dispositivo de novo.

linux.synchealth.thisislesscertainthan = isto é menos certo do que uma conexão direta.

linux.technical.heldnote = itens retidos neste computador não puderam ser entregues ou concluídos. o app tenta de novo, por conta própria, os itens recusados. exclua um aqui só se você não quiser guardá-lo.

linux.technical.removeconfirm = excluir este item retido deste computador? isto não pode ser desfeito.

linux.technical.removefailed = não foi possível excluir esse item agora. tente novamente em um instante.

linux.technical.removing = excluindo…

linux.terminal.control.bringold = transferindo o que aguarda

linux.terminal.control.confirmationsolstoneappisnt = { $confirmation } o app solstone não está em execução; isto passa a valer quando ele iniciar.

linux.terminal.control.couldnotmovesolstonetmux = não foi possível mover para este app o solstone for { $literal1 }: { $error }

linux.terminal.control.couldnotreachsolstoneapp = não foi possível alcançar o app solstone: { $error }

linux.terminal.control.couldnotrecordmoveyet = ainda não foi possível gravar a transferência: { $error }

linux.terminal.control.couldnotsavethaterror = não foi possível salvar isto: { $error }

linux.terminal.control.ignoredsettingkey = { $ws1 }configuração ignorada: { $key }

linux.terminal.control.isoff = o terminal está desativado.

linux.terminal.control.ison = o terminal está ativado.

linux.terminal.control.morethanoneoldpairing = { $ws1 }mais de um pareamento antigo: { $value1 }

linux.terminal.control.moving = movendo para este app o solstone for tmux.

linux.terminal.control.movingsolstonetmuxneedsok = a transferência do solstone for { $literal1 } precisa da sua confirmação. execute isto em um terminal, ou acrescente --yes a `terminal adopt-{ $literal1 }`.

linux.terminal.control.movingsolstonetmuxphase = { $ws1 }movendo para este app o solstone for { $literal2 }: { $phase }

linux.terminal.control.newterminalhistoryfromhere = { $ws1 }histórico de terminal novo a partir daqui, e o que já está no seu diário permanece ({ $reason })

linux.terminal.control.nosolstonetmuxmove = não há solstone for { $literal1 } a mover para este app.

linux.terminal.control.problem = { $ws1 }problema: { $value1 }

linux.terminal.control.recordmovingsolstonetmuxcan = o registro da transferência do solstone for { $literal1 } não pode ser lido: { $value1 }. fale com o suporte e não o exclua.

linux.terminal.control.screenaudiorestartappafter = tela e áudio: reinicie o app depois de entrar na sessão da área de trabalho aqui

linux.terminal.control.screenisoff = tela, áudio e atividade da área de trabalho estão desativados.

linux.terminal.control.screenison = tela, áudio e atividade da área de trabalho estão ativados.

linux.terminal.control.screenoffstatus = tela, áudio e atividade da área de trabalho: desativados

linux.terminal.control.solstoneappdidnotanswer = o app solstone não respondeu a tempo; tente novamente em um instante

linux.terminal.control.solstoneappdidnotanswer2 = o app solstone não respondeu, então nada mudou; tente novamente em um instante.

linux.terminal.control.solstoneappisstartingtry = o app solstone está iniciando; tente novamente em um instante.

linux.terminal.control.solstoneappisstillmoving = o app solstone ainda está movendo para este app o solstone for { $literal1 }; ele termina por conta própria.

linux.terminal.control.solstoneappneedsrestartingbefore = o app solstone precisa reiniciar antes de poder mover para este app o solstone for { $literal1 }.

linux.terminal.control.solstonetmuxhasalreadymoved = o solstone for { $literal1 } já foi movido para este app.

linux.terminal.control.solstonetmuxhasmoved = o solstone for { $literal1 } foi movido para este app.

linux.terminal.control.solstonetmuxhasmovedsolstone = o solstone for { $literal1 } foi movido para este app. o app solstone termina o resto quando inicia.

linux.terminal.control.solstonetmuxisstillinstalled = o solstone for { $literal1 } ainda está instalado neste computador, então o terminal fica desativado por enquanto

linux.terminal.control.stopold = parando o app antigo

linux.terminal.control.thismovessolstonetmuxinto = isto move para este app o solstone for { $literal1 }, e ele para de vez. o que ele ainda tem aguardando vai para o seu diário por este app, e o que não pode ir permanece neste computador. se este app ainda não está pareado, ele pareia com o diário que o solstone for { $literal1 } usa. mover agora? [y/N]

linux.terminal.control.tmux = { $ws1 }{ $literal2 }: { $value1 }

linux.terminal.control.waitinganswer = { $ws1 }aguardando: { $answer }

linux.terminal.malformedcommand = comando malformado

linux.terminal.state.stoppedbyerrorrestartingerror = parado por um erro, reiniciando: { $error }

linux.terminal.takeover.couldnotremoveerror = não foi possível remover { $value1 }: { $error }

linux.terminal.takeover.isnotsolstonetmuxservice = { $value1 } não é o serviço do solstone for { $literal1 }, então nada foi alterado.

linux.terminal.takeoverrunner.couldnotsaveterminalsettings = não foi possível salvar as configurações do terminal: { $error }

linux.terminal.takeoverrunner.couldnotturnterminalerror = não foi possível ativar o terminal: { $error }

linux.terminal.warning = aviso: { $detail }

linux.tile.manage = gerenciar nos tiles

linux.tile.moreoptions = mais opções

linux.tile.notice.busy = há tiles demais abertos no seu diário. feche um que você não esteja usando, ou tente novamente mais tarde.

linux.tile.notice.cantopenhere = os tiles não abrem neste computador.

linux.tile.notice.closed = este tile fechou. abra de novo no início, se ainda estiver lá.

linux.tile.notice.offline = seu diário não está acessível agora. reconecte para abrir este tile.

linux.tile.reload = recarregar

linux.tile.reloadtile = recarregar tile

linux.tile.unpin = remover do início

linux.tray.aboutsolstone = sobre o solstone

linux.tray.cachexmb = cache: { $value1 } MB

linux.tray.cantcheckwhichsessionisinfront = não é possível verificar qual sessão está em primeiro plano

linux.tray.cantreachyourdesktop = não é possível alcançar a sua área de trabalho

linux.tray.connectedallcaughtup = conectado · tudo em dia

linux.tray.connectedwaitingunconfirmed = conectado · aguardando sincronizar

linux.tray.connecting = conectando…

linux.tray.idlescreeninactive = inativo (tela inativa)

linux.tray.n15minutes = 15 minutos

linux.tray.n1hour = 1 hora

linux.tray.n30minutes = 30 minutos

linux.tray.notpaired = não pareado

linux.tray.notrunning = não está em execução

linux.tray.openjournal = abrir o diário

linux.tray.opensettings = abrir configurações

linux.tray.pausedxmremaining = { $count ->
    [one] em pausa ({ $count } minuto restante)
    [many] em pausa ({ $count } de minutos restantes)
   *[other] em pausa ({ $count } minutos restantes)
}

linux.tray.quitsolstone = encerrar o solstone

linux.tray.resume = retomar

linux.tray.resumexmremaining = { $count ->
    [one] retomar ({ $count } minuto restante)
    [many] retomar ({ $count } de minutos restantes)
   *[other] retomar ({ $count } minutos restantes)
}

linux.tray.screenintakecantstart = a recepção da tela não pode iniciar

linux.tray.screenintakecouldntstart = a recepção da tela não pôde iniciar

linux.tray.screenneedsattention = a tela precisa de atenção

linux.tray.screensharingnotallowed = o compartilhamento de tela não foi permitido

linux.tray.tooltip = { $status }{ $break }{ $health }

linux.tray.untiliresume = até eu retomar

linux.tray.waitingforscreenintake = aguardando a recepção da tela

linux.tray.waitingforyourdesktop = aguardando a sua área de trabalho

linux.tray.waitingnoneofyoursessionsisinfront = aguardando (nenhuma das suas sessões está em primeiro plano)

linux.tray.waitingyoursessionisntinfront = aguardando (a sua sessão não está em primeiro plano)

linux.ui.terminalterminalstatus = terminal: { $terminal-status }

linux.welcome.alert = conecte o seu diário para receber alertas dele.

linux.welcome.another = usar outro computador

linux.welcome.back = ‹ voltar

linux.welcome.begin = vamos começar a lembrar

linux.welcome.confirm = quando você confirmar, as lembranças que aguardam vão para este diário.

linux.welcome.connect = conectar o seu diário

linux.welcome.connectsubmit = conectar

linux.welcome.create = criar o seu diário

linux.welcome.demodevices = dispositivos

linux.welcome.demonetwork = rede

linux.welcome.demopair = parear um dispositivo

linux.welcome.existing = eu já tenho um diário

linux.welcome.find = abra o painel do seu diário no computador em que ele está em execução ou em qualquer dispositivo já pareado com ele. em um celular, comece por "mais". na página de rede, role até dispositivos e escolha parear um dispositivo.

linux.welcome.here = neste dispositivo

linux.welcome.intro = você pode começar agora. as suas lembranças aguardam neste dispositivo até você conectar o seu diário.

linux.welcome.legendbook = no seu diário

linux.welcome.legenddevice = neste dispositivo

linux.welcome.legendplay = repetir a animação

linux.welcome.linux = linux

linux.welcome.local = as suas lembranças aguardam neste dispositivo até você conectar o seu diário.

linux.welcome.mac = mac

linux.welcome.range = conecte o seu diário primeiro, para você ter que escolher só uma vez até onde voltar.

linux.welcome.save = este dispositivo não pôde salvar a sua escolha. tente novamente.

linux.welcome.service = inicie o app solstone pela tela de início para usar um link de pareamento.

linux.welcome.some = algumas lembranças estão aguardando neste dispositivo.

linux.welcome.startingdetail = iniciando o app solstone para você colar um link de pareamento.

linux.welcome.title = boas-vindas ao solstone.

linux.welcome.unknown = este dispositivo ainda não consegue mostrar a contagem completa.

linux.welcome.waiting = { $count ->
    [one] { $formatted } lembrança aguardando
    [many] { $formatted } de lembranças aguardando
   *[other] { $formatted } lembranças aguardando
}

linux.welcome.where = mostrar onde

linux.welcome.windows = windows

linux.window.addmore = adicionar mais

linux.window.allcaughtup = tudo em dia

linux.window.audioactivityonly = na página da tela, desative "só atividade", salve as configurações e depois reinicie o app.

linux.window.audiobreath = o app solstone recebe som para o seu diário, mesmo quando a tela está desativada.

linux.window.audioinputs = microfone e som do computador

linux.window.audiounavailable = verifique as configurações de som e depois desative o áudio e ative de novo.

linux.window.brightharbor = bright · harbor

linux.window.browserdiscard = descartar as páginas do navegador que aguardam

linux.window.browserdiscardcommit = descartar páginas

linux.window.browserdiscardconfirm = as páginas do navegador que ainda aguardam ir para o seu diário serão excluídas deste computador.

linux.window.browserdiscarded = descartadas

linux.window.browserdiscardfailed = não foi possível terminar de descartar. o que resta ainda está neste computador.

linux.window.browserroomfull = o espaço para páginas do navegador neste computador está cheio. nenhuma página nova entra até que as páginas que aguardam vão para o seu diário ou você as descarte.

linux.window.browsers = navegadores

linux.window.browsersbreath = nos sites que você permite, a extensão solstone recebe o texto da página e o layout aproximado, e tudo entra no seu diário.

linux.window.browsersgap = as páginas entram pela extensão solstone. não há um interruptor para ela aqui.

linux.window.cancel = cancelar

linux.window.checkingyourjournal = verificando o seu diário.

linux.window.choosefiles = escolher arquivos…

linux.window.choosenewdownloadname = escolha um nome novo para manter o arquivo que já existe

linux.window.close = fechar

linux.window.connectajournal = conectar um diário

linux.window.connected = conectado

linux.window.connection = conexão

linux.window.everythinginyourjournal = tudo está no seu diário

linux.window.files = arquivos

linux.window.foregroundtitleurlidle = { $route }; primeiro plano { $foreground }; título { $title }; url { $url }; inativo { $idle }

linux.window.goesalongwithit = vai junto

linux.window.help = ajuda

linux.window.home = ‹ início

linux.window.home.vcb176487 = início

linux.window.import = importação

linux.window.keptonthiscomputer = guardado neste computador

linux.window.kilobytes = { $size } KB

linux.window.lastreached = último contato

linux.window.lasttakenin = última recepção

linux.window.leftout = de fora

linux.window.megabytes = { $size } MB

linux.window.nothingyet = nada ainda

linux.window.notpaired = não pareado

linux.window.obsidian = { $literal1 }

linux.window.offsub = ative a qualquer momento.

linux.window.ok = ok

linux.window.onthisdevice = neste dispositivo

linux.window.pause = pausar ▾

linux.window.recent = recentes

linux.window.remove = remover

linux.window.remove.vf022f0fa = remover { $value1 }?

linux.window.resume = retomar

linux.window.screen = tela

linux.window.screenactivityfailed = não foi possível salvar a atividade da área de trabalho neste computador. verifique o espaço livre e depois escolha tentar novamente.

linux.window.screenaudioandactivitystillon = o áudio e a atividade ainda estão ativados.

linux.window.screenaudiostillon = o áudio ainda está ativado.

linux.window.screenbreath = o app solstone recebe o que está na sua tela para o seu diário. a atividade da área de trabalho começa com a tela, a menos que você a desative abaixo.

linux.window.screenloginunavailable = não é possível verificar qual sessão está em primeiro plano.

linux.window.screenloginunavailabledetail = não é possível verificar qual sessão está em primeiro plano. verifique se { $literal1 } está em execução e depois escolha tentar novamente.

linux.window.screenmissingelements = a recepção da tela não pode iniciar: falta { $elements } em { $literal1 }. instale os plugins { $literal2 }, good e base de { $literal1 } com o gerenciador de pacotes e depois escolha tentar novamente.

linux.window.screenmissingelementsx11 = a recepção da tela não pode iniciar: falta { $elements } em { $literal1 }. instale os plugins good e base de { $literal1 } com o gerenciador de pacotes e depois escolha tentar novamente.

linux.window.screenretrying = a recepção da tela não iniciou na primeira tentativa. tentando de novo daqui a pouco.

linux.window.screensharingnotallowed = o compartilhamento de tela não foi permitido. escolha tentar novamente para compartilhar a sua tela, ou desative a tela para interromper a atividade da área de trabalho.

linux.window.screensound = o som cobre o seu microfone e o que este computador reproduz. se um não estiver disponível, o outro continua entrando.

linux.window.screenstartfailed = a recepção da tela não pôde iniciar.

linux.window.screenunreachable = não é possível alcançar a sua área de trabalho.

linux.window.screenunreachabledetail = não é possível alcançar a sua sessão de área de trabalho. escolha tentar novamente, ou saia da sessão e entre de novo.

linux.window.screenwaiting = aguardando receber a tela.

linux.window.sidebar = barra lateral

linux.window.sofar = até agora

linux.window.somethingyouwereaddingdidntfinish = algo que você estava adicionando não terminou de ser salvo. adicione de novo.

linux.window.sources = fontes

linux.window.startatlogin = abrir ao entrar

linux.window.startsatlogin = o app solstone inicia quando você entra na sessão deste computador.

linux.window.status = estado

linux.window.status.vaff1290e = ‹ estado

linux.window.takeoutphotos.action.addmissingparts = adicionar as partes que faltam…

linux.window.takeoutphotos.action.addmoreparts = adicionar mais partes…

linux.window.takeoutphotos.action.cancel = cancelar

linux.window.takeoutphotos.action.cancelimport = cancelar a importação

linux.window.takeoutphotos.action.cancelscan = cancelar a análise

linux.window.takeoutphotos.action.chooseanotherfolder = escolher outra pasta…

linux.window.takeoutphotos.action.choosearchives = escolher partes do arquivo compactado…

linux.window.takeoutphotos.action.chooseexporttoresume = escolher a exportação para retomar…

linux.window.takeoutphotos.action.choosefolder = escolher a pasta descompactada…

linux.window.takeoutphotos.action.close = fechar

linux.window.takeoutphotos.action.dismiss = dispensar

linux.window.takeoutphotos.action.done = concluído

linux.window.takeoutphotos.action.locateexport = localizar a exportação…

linux.window.takeoutphotos.action.openreview = revisar no seu diário

linux.window.takeoutphotos.action.openupdates = abrir atualizações

linux.window.takeoutphotos.action.remove = remover

linux.window.takeoutphotos.action.removea11y = remover { $name } da seleção

linux.window.takeoutphotos.action.rescantoresume = analisar de novo para retomar

linux.window.takeoutphotos.action.scanagain = analisar de novo

linux.window.takeoutphotos.action.scanexport = analisar a exportação

linux.window.takeoutphotos.action.startfreshscan = começar uma análise nova

linux.window.takeoutphotos.action.stophere = parar aqui

linux.window.takeoutphotos.action.tryagain = tentar novamente

linux.window.takeoutphotos.action.viewinjournal = ver no seu diário

linux.window.takeoutphotos.availability.featuredisabled = a análise de fotos do Google Takeout ainda não está pronta nesta versão. a sua exportação continua onde está e não é copiada.

linux.window.takeoutphotos.availability.markunconfirmed = confirme a marca do seu diário antes de analisar uma exportação do Google Takeout. nada vai para o seu diário até você confirmar.

linux.window.takeoutphotos.availability.offline = seu diário não está acessível agora. o app solstone precisa do seu diário para escolher quais fotos memoráveis importar. tente novamente quando houver conexão.

linux.window.takeoutphotos.availability.serviceunavailable = a análise de fotos do Google Takeout não está disponível agora. a sua exportação continua onde está e não é copiada.

linux.window.takeoutphotos.availability.unpaired = conecte um diário para importar fotos do Google Takeout. o seu diário escolhe quais fotos memoráveis importar.

linux.window.takeoutphotos.cancelconfirm.heading = parar de importar fotos?

linux.window.takeoutphotos.cancelconfirm.keepgoing = continuar

linux.window.takeoutphotos.cancelconfirm.matched = { $count ->
    [one] { $display } foto já correspondeu a uma foto no seu diário e permanece ligada.
    [many] { $display } de fotos já corresponderam a fotos no seu diário e permanecem ligadas.
   *[other] { $display } fotos já corresponderam a fotos no seu diário e permanecem ligadas.
}

linux.window.takeoutphotos.cancelconfirm.received = { $count ->
    [one] { $display } foto já chegou ao seu diário e permanece lá; você pode revisar esta importação ou excluir fotos individuais no seu diário.
    [many] { $display } de fotos já chegaram ao seu diário e permanecem lá; você pode revisar esta importação ou excluir fotos individuais no seu diário.
   *[other] { $display } fotos já chegaram ao seu diário e permanecem lá; você pode revisar esta importação ou excluir fotos individuais no seu diário.
}

linux.window.takeoutphotos.cancelconfirm.remaining = { $count ->
    [one] { $display } foto restante não será importada.
    [many] { $display } de fotos restantes não serão importadas.
   *[other] { $display } fotos restantes não serão importadas.
}

linux.window.takeoutphotos.cancelconfirm.stop = parar de importar fotos

linux.window.takeoutphotos.cancelconfirm.untouched = a sua exportação permanece intacta.

linux.window.takeoutphotos.cancelled.bodynone = nada foi adicionado ao seu diário. a sua exportação continua onde está.

linux.window.takeoutphotos.cancelled.heading = importação cancelada

linux.window.takeoutphotos.cancelled.nomore = não vão entrar mais fotos. a sua exportação continua onde está.

linux.window.takeoutphotos.cancelled.received = { $count ->
    [one] { $display } foto que já chegou permanece no seu diário.
    [many] { $display } de fotos que já chegaram permanecem no seu diário.
   *[other] { $display } fotos que já chegaram permanecem no seu diário.
}

linux.window.takeoutphotos.cancelled.stoppedheading = importação interrompida

linux.window.takeoutphotos.completed.availability = { $count ->
    [one] se o seu diário a guardar, ela aparece no dia dela depois que o seu diário a descrever.
    [many] as fotos que o seu diário guardar aparecem nos dias delas depois que o seu diário as descrever.
   *[other] as fotos que o seu diário guardar aparecem nos dias delas depois que o seu diário as descrever.
}

linux.window.takeoutphotos.completed.localdups = { $count ->
    [one] { $display } cópia duplicada dentro desta exportação foi consolidada neste computador.
    [many] { $display } de cópias duplicadas dentro desta exportação foram consolidadas neste computador.
   *[other] { $display } cópias duplicadas dentro desta exportação foram consolidadas neste computador.
}

linux.window.takeoutphotos.completed.maincopyplain = a sua exportação permanece onde está, como a sua cópia principal.

linux.window.takeoutphotos.completed.maincopyreceived = a sua exportação continua onde está, como a sua cópia principal. você pode revisar esta importação ou excluir fotos individuais no seu diário.

linux.window.takeoutphotos.completed.matched.allbody = { $count ->
    [one] a { $display } foto escolhida correspondeu a uma foto que já está no seu diário e foi ligada sem adicionar outra cópia.
    [many] todas as { $display } de fotos escolhidas corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
   *[other] todas as { $display } fotos escolhidas corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
}

linux.window.takeoutphotos.completed.matched.heading = fotos do Google Takeout correspondentes

linux.window.takeoutphotos.completed.matched.partialbody = { $count ->
    [one] { $display } foto escolhida correspondeu a uma foto que já está no seu diário e foi ligada sem adicionar outra cópia.
    [many] { $display } de fotos escolhidas corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
   *[other] { $display } fotos escolhidas corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
}

linux.window.takeoutphotos.completed.otherleftout = { $count ->
    [one] { $display } outra foto escolhida foi deixada de fora antes no seu diário e permaneceu de fora.
    [many] { $display } de outras fotos escolhidas foram deixadas de fora antes no seu diário e permaneceram de fora.
   *[other] { $display } outras fotos escolhidas foram deixadas de fora antes no seu diário e permaneceram de fora.
}

linux.window.takeoutphotos.completed.othermatched = { $count ->
    [one] { $display } outra foto escolhida correspondeu a uma foto que já está no seu diário e foi ligada sem adicionar outra cópia.
    [many] { $display } de outras fotos escolhidas corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
   *[other] { $display } outras fotos escolhidas corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
}

linux.window.takeoutphotos.completed.othersuppressed = { $count ->
    [one] { $display } outra foto escolhida já tinha sido removida do seu diário e continuou de fora.
    [many] { $display } de outras fotos escolhidas já tinham sido removidas do seu diário e continuaram de fora.
   *[other] { $display } outras fotos escolhidas já tinham sido removidas do seu diário e continuaram de fora.
}

linux.window.takeoutphotos.completed.received.heading = fotos do Google Takeout recebidas

linux.window.takeoutphotos.completed.received.plain = { $count ->
    [one] { $display } foto chegou ao seu diário.
    [many] { $display } de fotos chegaram ao seu diário.
   *[other] { $display } fotos chegaram ao seu diário.
}

linux.window.takeoutphotos.completed.received.single = { $count ->
    [one] { $display } foto chegou ao seu diário ({ $date }).
    [many] { $display } de fotos chegaram ao seu diário ({ $date }).
   *[other] { $display } fotos chegaram ao seu diário ({ $date }).
}

linux.window.takeoutphotos.completed.received.span = { $display } fotos chegaram ao seu diário ({ $earliest } a { $latest }).

linux.window.takeoutphotos.completed.stayedout.allleftout = { $count ->
    [one] a { $display } foto escolhida foi deixada de fora antes no seu diário e permaneceu de fora.
    [many] todas as { $display } de fotos escolhidas foram deixadas de fora antes no seu diário e permaneceram de fora.
   *[other] todas as { $display } fotos escolhidas foram deixadas de fora antes no seu diário e permaneceram de fora.
}

linux.window.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
    [one] a { $display } foto escolhida já tinha sido removida do seu diário e continuou de fora.
    [many] todas as { $display } de fotos escolhidas já tinham sido removidas do seu diário e continuaram de fora.
   *[other] todas as { $display } fotos escolhidas já tinham sido removidas do seu diário e continuaram de fora.
}

linux.window.takeoutphotos.completed.stayedout.heading = nenhuma foto nova adicionada

linux.window.takeoutphotos.destination = destino

linux.window.takeoutphotos.details.leftoutreceipt = { $count ->
    [one] { $display } foto deixada de fora antes no seu diário (permaneceu de fora)
    [many] { $display } de fotos deixadas de fora antes no seu diário (permaneceram de fora)
   *[other] { $display } fotos deixadas de fora antes no seu diário (permaneceram de fora)
}

linux.window.takeoutphotos.details.linked = { $count ->
    [one] { $display } já tinha correspondência no seu diário (ligada)
    [many] { $display } já tinham correspondência no seu diário (ligadas)
   *[other] { $display } já tinham correspondência no seu diário (ligadas)
}

linux.window.takeoutphotos.details.localdups = { $count ->
    [one] { $display } cópia duplicada consolidada na exportação
    [many] { $display } de cópias duplicadas consolidadas na exportação
   *[other] { $display } cópias duplicadas consolidadas na exportação
}

linux.window.takeoutphotos.details.otherleftout = { $count ->
    [one] { $display } outro item deixado de fora
    [many] { $display } de outros itens deixados de fora
   *[other] { $display } outros itens deixados de fora
}

linux.window.takeoutphotos.details.summary = detalhes da importação

linux.window.takeoutphotos.details.suppressed = { $count ->
    [one] { $display } já tinha sido removida do seu diário (continuou de fora)
    [many] { $display } já tinham sido removidas do seu diário (continuaram de fora)
   *[other] { $display } já tinham sido removidas do seu diário (continuaram de fora)
}

linux.window.takeoutphotos.details.unreadable = { $count ->
    [one] { $display } item ilegível ignorado
    [many] { $display } de itens ilegíveis ignorados
   *[other] { $display } itens ilegíveis ignorados
}

linux.window.takeoutphotos.details.unsupported = { $count ->
    [one] { $display } foto em formato não aceito ignorada
    [many] { $display } de fotos em formatos não aceitos ignoradas
   *[other] { $display } fotos em formatos não aceitos ignoradas
}

linux.window.takeoutphotos.discovery.a11y.scanphotos = revisar e analisar fotos de { $name }

linux.window.takeoutphotos.discovery.action.scanphotos = analisar fotos…

linux.window.takeoutphotos.discovery.guarantee = a análise é feita no próprio lugar. o arquivo compactado inteiro não é copiado, só entram as fotos memoráveis, e a sua exportação continua sendo a cópia principal.

linux.window.takeoutphotos.discovery.kindphotos = possível exportação do Google Fotos

linux.window.takeoutphotos.discovery.kindphotosmixedexport = possível exportação do Google Fotos · exportação mista

linux.window.takeoutphotos.discovery.kindphotosmixedzip = possível exportação do Google Fotos · ZIP misto

linux.window.takeoutphotos.discovery.mixedcaveat = outros produtos do Google Takeout nesta exportação não são importados aqui. para importar outro produto compatível do Google Takeout, peça uma exportação separada sem o Google Fotos.

linux.window.takeoutphotos.discovery.reasonphotos = a lista do ZIP corresponde ao Google Fotos.

linux.window.takeoutphotos.discovery.reasonphotosgroup = { $count ->
    [one] a lista do ZIP corresponde ao Google Fotos em { $display } parte.
    [many] as listas do ZIP correspondem ao Google Fotos em { $display } de partes.
   *[other] as listas do ZIP correspondem ao Google Fotos em { $display } partes.
}

linux.window.takeoutphotos.empty.noeligible.body = o app solstone não encontrou nenhuma foto JPEG ou PNG elegível para verificar nesta exportação. a sua exportação permanece intacta.

linux.window.takeoutphotos.empty.noeligible.heading = nenhuma foto elegível para verificar

linux.window.takeoutphotos.empty.nomemorable.body = { $count ->
    [one] nenhuma foto memorável saiu da { $display } foto verificada. a sua exportação permanece intacta.
    [many] nenhuma foto memorável saiu das { $display } de fotos verificadas. a sua exportação permanece intacta.
   *[other] nenhuma foto memorável saiu das { $display } fotos verificadas. a sua exportação permanece intacta.
}

linux.window.takeoutphotos.empty.nomemorable.heading = nenhuma foto memorável para importar

linux.window.takeoutphotos.empty.nophotos.body = o app solstone não encontrou nenhum arquivo de foto para verificar nesta exportação. a sua exportação permanece intacta.

linux.window.takeoutphotos.empty.nophotos.heading = nenhuma foto encontrada para verificar

linux.window.takeoutphotos.failed.archive.body = uma ou mais partes do arquivo compactado parecem danificadas ou incompletas. baixe de novo a parte afetada ou peça uma exportação nova no Google Takeout e depois tente novamente. nada foi copiado.

linux.window.takeoutphotos.failed.archive.bodypartial = uma ou mais partes do arquivo compactado parecem danificadas ou incompletas. baixe de novo a parte afetada ou peça ao Google Takeout uma exportação nova e analise de novo para importar as fotos restantes. a sua exportação continua onde está.

linux.window.takeoutphotos.failed.archive.heading = não foi possível ler este arquivo compactado

linux.window.takeoutphotos.failed.encrypted.body = o app solstone não consegue analisar um arquivo compactado protegido por senha. descompacte primeiro e escolha a pasta. nada foi copiado.

linux.window.takeoutphotos.failed.encrypted.heading = não foi possível ler o arquivo compactado criptografado

linux.window.takeoutphotos.failed.folder.body = o app solstone não conseguiu terminar de ler esta pasta. verifique se ela contém arquivos locais legíveis, sem atalhos, aliases ou espaços reservados só na nuvem, e depois tente novamente. nada foi copiado.

linux.window.takeoutphotos.failed.folder.bodypartial = o app solstone não conseguiu terminar de ler esta pasta. verifique se ela contém arquivos locais legíveis, sem atalhos, aliases ou espaços reservados somente na nuvem, e analise de novo para importar as fotos restantes. a sua exportação continua onde está.

linux.window.takeoutphotos.failed.folder.heading = não foi possível ler esta pasta de exportação

linux.window.takeoutphotos.failed.generic.body = algo deu errado antes de a importação terminar. a sua exportação permanece onde está e não é copiada.

linux.window.takeoutphotos.failed.generic.bodymsg = { $errorMessage } a sua exportação permanece onde está e não é copiada.

linux.window.takeoutphotos.failed.generic.bodypartial = algo deu errado antes de a importação terminar. a sua exportação permanece onde está.

linux.window.takeoutphotos.failed.generic.bodypartialmsg = { $errorMessage } a sua exportação permanece onde está.

linux.window.takeoutphotos.failed.generic.heading = não foi possível concluir a importação de fotos do Google Takeout

linux.window.takeoutphotos.failed.limit.body = esta exportação tem mais arquivos ou dados do que uma única importação no próprio lugar consegue conter. peça ao Google Takeout uma exportação completa mais específica, em vez de deixar de fora as partes numeradas. nada foi copiado.

linux.window.takeoutphotos.failed.limit.bodypartial = esta exportação passou do limite de uma única importação no próprio lugar. peça ao Google Takeout uma exportação completa mais específica, em vez de deixar de fora as partes numeradas. a sua exportação continua onde está.

linux.window.takeoutphotos.failed.limit.heading = a exportação é grande demais para importar de uma vez

linux.window.takeoutphotos.failed.limittgz.body = esta exportação TGZ passou do limite de uma importação de TGZ. descompacte-a primeiro e escolha a pasta, ou peça ao Google Takeout um ZIP ou uma exportação completa mais específica. nada foi copiado.

linux.window.takeoutphotos.failed.limittgz.bodypartial = esta exportação TGZ passou do limite de uma importação de TGZ. descompacte-a primeiro e escolha a pasta, ou peça ao Google Takeout um ZIP ou uma exportação completa mais específica para importar as fotos restantes. a sua exportação continua onde está.

linux.window.takeoutphotos.failed.limittgz.heading = a exportação é grande demais para uma importação de TGZ

linux.window.takeoutphotos.failed.space.body = libere espaço onde o seu diário fica e depois comece de novo. a sua exportação permanece onde está.

linux.window.takeoutphotos.failed.space.bodypartial = libere espaço onde o seu diário fica e analise de novo a sua exportação sem alterações para importar o restante. a sua exportação continua onde está.

linux.window.takeoutphotos.failed.space.heading = não há espaço suficiente para o seu diário

linux.window.takeoutphotos.heading = fotos do Google Takeout

linux.window.takeoutphotos.how.b1 = o app solstone lê localmente as datas das fotos, os lugares, os favoritos e se um item é uma captura de tela, é compartilhado ou está na lixeira, a partir das suas partes ZIP ou TGZ ou de uma pasta de exportação descompactada.

linux.window.takeoutphotos.how.b2 = o seu diário escolhe quais fotos memoráveis pertencem aos seus dias só a partir desses detalhes; caminhos de arquivo, nomes de arquivo, nomes de álbum e listas de pessoas permanecem neste computador.

linux.window.takeoutphotos.how.b3 = nenhuma imagem de foto vai para o seu diário até você confirmar, e então só entram cópias pequenas das fotos escolhidas.

linux.window.takeoutphotos.how.b4 = fotos compartilhadas ficam de fora, a menos que você as tenha marcado como favoritas.

linux.window.takeoutphotos.how.b5 = esta versão lê fotos JPEG e PNG; os vídeos são ignorados, e outros formatos de foto, como HEIC, são ignorados e contados.

linux.window.takeoutphotos.how.b6 = arquivos compactados TGZ precisam de uma segunda leitura local das fotos escolhidas depois que você confirma.

linux.window.takeoutphotos.how.b7 = espaços reservados somente na nuvem não são baixados, e isto nunca entra numa conta do Google nem continua verificando a sua exportação por conta própria.

linux.window.takeoutphotos.how.trigger = como a análise funciona

linux.window.takeoutphotos.interrupted.changedheading = em pausa · a exportação mudou

linux.window.takeoutphotos.interrupted.changedscanbody = como a exportação mudou durante a análise, comece uma análise nova. nada foi para o seu diário.

linux.window.takeoutphotos.interrupted.changedtransferbody = como a exportação mudou desde a análise, comece uma análise nova para importar as fotos restantes.

linux.window.takeoutphotos.interrupted.errorbodyinplace = algo interrompeu esta importação antes de ela terminar. analise de novo a sua exportação sem alterações e confirme de novo para importar as fotos restantes.

linux.window.takeoutphotos.interrupted.errorbodyinplacemsg = { $errorMessage } analise de novo a sua exportação sem alterações e confirme de novo para importar as fotos restantes.

linux.window.takeoutphotos.interrupted.errorbodyrechoose = algo interrompeu esta importação antes de ela terminar. escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação das fotos restantes.

linux.window.takeoutphotos.interrupted.errorbodyrechoosemsg = { $errorMessage } escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação das fotos restantes.

linux.window.takeoutphotos.interrupted.missingbody = reconecte a unidade ou localize a exportação sem alterações para analisar de novo e terminar de importar o restante.

linux.window.takeoutphotos.interrupted.missingheading = não foi possível retomar · exportação não encontrada

linux.window.takeoutphotos.interrupted.offlineautobody = retoma automaticamente se o seu diário reconectar antes de esta execução expirar; caso contrário, você pode analisar de novo a sua exportação sem alterações para terminar.

linux.window.takeoutphotos.interrupted.offlineautoheading = em pausa · aguardando o seu diário

linux.window.takeoutphotos.interrupted.offlinemanualheading = em pausa · diário inacessível

linux.window.takeoutphotos.interrupted.offlinemanualinplacebody = não foi possível conectar ao seu diário. quando ele reconectar, analise de novo a sua exportação sem alterações e confirme de novo para importar as fotos restantes.

linux.window.takeoutphotos.interrupted.offlinemanualrechoosebody = não foi possível conectar ao seu diário. quando ele reconectar, escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação das fotos restantes.

linux.window.takeoutphotos.interrupted.restartbodyinplace = { $count ->
    [one] ainda falta importar { $display } foto. analise de novo a sua exportação sem alterações e confirme de novo para importá-la.
    [many] ainda falta importar { $display } de fotos. analise de novo a sua exportação sem alterações e confirme de novo para importar o restante.
   *[other] ainda falta importar { $display } fotos. analise de novo a sua exportação sem alterações e confirme de novo para importar o restante.
}

linux.window.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
    [one] ainda falta importar { $display } foto. escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação dela.
    [many] ainda falta importar { $display } de fotos. escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação do restante.
   *[other] ainda falta importar { $display } fotos. escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação do restante.
}

linux.window.takeoutphotos.interrupted.restartbodyunknown = a sua importação anterior não terminou. escolha de novo a sua exportação sem alterações para analisar outra vez e confirmar a importação das fotos restantes.

linux.window.takeoutphotos.interrupted.restartheadingcounts = { $count ->
    [one] importação em pausa em { $doneDisplay } de { $totalDisplay } foto escolhida
    [many] importação em pausa em { $doneDisplay } de { $totalDisplay } de fotos escolhidas
   *[other] importação em pausa em { $doneDisplay } de { $totalDisplay } fotos escolhidas
}

linux.window.takeoutphotos.interrupted.restartheadingplain = importação em pausa

linux.window.takeoutphotos.interrupted.scanbody = nada foi para o seu diário. a sua exportação permanece onde está.

linux.window.takeoutphotos.interrupted.scanheading = a análise não terminou

linux.window.takeoutphotos.issue.cloud.body = o app solstone não abre espaços reservados só na nuvem, para não disparar downloads. baixe a exportação completa localmente primeiro e depois escolha-a de novo.

linux.window.takeoutphotos.issue.cloud.heading = { $count ->
    [one] { $display } arquivo não está baixado neste computador
    [many] { $display } de arquivos não estão baixados neste computador
   *[other] { $display } arquivos não estão baixados neste computador
}

linux.window.takeoutphotos.issue.gap.bodyplural = o Google Takeout pode pôr uma foto numa parte e o arquivo de data dela em outra. adicione as partes { $missing } antes da análise, para as fotos corresponderem aos arquivos de data entre as partes.

linux.window.takeoutphotos.issue.gap.bodysingular = o Google Takeout pode pôr uma foto numa parte e o arquivo de data dela em outra. adicione a parte { $missing } antes da análise, para as fotos corresponderem aos arquivos de data entre as partes.

linux.window.takeoutphotos.issue.gap.headingplural = faltam as partes { $missing }

linux.window.takeoutphotos.issue.gap.headingsingular = falta a parte { $missing }

linux.window.takeoutphotos.issue.location.body = escolha arquivos ou uma pasta em uma unidade local, não um atalho, alias ou pasta de rede. nada foi copiado.

linux.window.takeoutphotos.issue.location.heading = local de exportação não aceito

linux.window.takeoutphotos.issue.mixed.body = escolha partes ZIP ou TGZ distintas e numeradas de uma única exportação do Google Takeout.

linux.window.takeoutphotos.issue.mixed.heading = estas partes não podem ser analisadas juntas

linux.window.takeoutphotos.issue.notphotos.body = o app solstone não encontrou uma exportação do Google Fotos no que você escolheu. os seus arquivos permanecem intactos.

linux.window.takeoutphotos.issue.notphotos.bodysuggested = isto parece { $kind }, e não o Google Fotos. escolha com "escolher arquivos…" em vez disso.

linux.window.takeoutphotos.issue.notphotos.heading = nenhuma exportação do Google Fotos encontrada aqui

linux.window.takeoutphotos.issue.pickerlimit.body = você pode escolher até 128 partes do arquivo compactado por vez, então esta seleção foi limpa, inclusive as partes escolhidas antes. escolha todas as partes de novo, em lotes de até 128, usando "adicionar mais partes…" antes de começar uma única análise. este limite não significa que você precise de uma exportação nova, e as importações anteriores e qualquer importação em pausa permanecem intactas.

linux.window.takeoutphotos.issue.pickerlimit.heading = partes demais do arquivo compactado escolhidas de uma vez

linux.window.takeoutphotos.issue.unreadable.body = o app solstone não conseguiu abrir esta exportação local. verifique se os arquivos podem ser lidos em uma unidade local e tente novamente. nada foi copiado.

linux.window.takeoutphotos.issue.unreadable.heading = não foi possível ler o que você escolheu

linux.window.takeoutphotos.picker.helper = selecione todas as partes ZIP ou TGZ de uma exportação, ou escolha uma pasta descompactada do Google Takeout.

linux.window.takeoutphotos.preparing.archives = { $count ->
    [one] { $display } parte do arquivo compactado selecionada ({ $size })
    [many] { $display } de partes do arquivo compactado selecionadas ({ $size })
   *[other] { $display } partes do arquivo compactado selecionadas ({ $size })
}

linux.window.takeoutphotos.preparing.folder = pasta de exportação descompactada: { $folder }

linux.window.takeoutphotos.preparing.tgznote = as partes TGZ são lidas de uma vez, então a análise e a importação das fotos escolhidas leem o arquivo compactado uma vez cada, localmente.

linux.window.takeoutphotos.preparing.unknowntotal = { $count ->
    [one] a parte { $parts } está selecionada. o Google Takeout não diz quantas partes há numa exportação, então adicione as partes restantes antes de analisar.
    [many] as partes { $parts } estão selecionadas. o Google Takeout não diz quantas partes há numa exportação, então adicione as partes restantes antes de analisar.
   *[other] as partes { $parts } estão selecionadas. o Google Takeout não diz quantas partes há numa exportação, então adicione as partes restantes antes de analisar.
}

linux.window.takeoutphotos.prescan.disclosure = a sua exportação continua exatamente onde está e segue como a sua cópia principal. o app solstone nunca copia o arquivo compactado inteiro, e só as fotos memoráveis entram, como cópias pequenas. uma exportação grande pode demorar para ser lida localmente.

linux.window.takeoutphotos.recap.leftout = { $count ->
    [one] { $display } foto escolhida foi deixada de fora antes no seu diário e permaneceu de fora.
    [many] { $display } de fotos escolhidas foram deixadas de fora antes no seu diário e permaneceram de fora.
   *[other] { $display } fotos escolhidas foram deixadas de fora antes no seu diário e permaneceram de fora.
}

linux.window.takeoutphotos.recap.matched = { $count ->
    [one] { $display } foto escolhida correspondeu a uma foto que já está no seu diário e permanece ligada.
    [many] { $display } de fotos escolhidas corresponderam a fotos que já estão no seu diário e permanecem ligadas.
   *[other] { $display } fotos escolhidas corresponderam a fotos que já estão no seu diário e permanecem ligadas.
}

linux.window.takeoutphotos.recap.none = nenhuma foto nova chegou ainda.

linux.window.takeoutphotos.recap.received = { $count ->
    [one] { $display } foto já chegou ao seu diário e permanece lá.
    [many] { $display } de fotos já chegaram ao seu diário e permanecem lá.
   *[other] { $display } fotos já chegaram ao seu diário e permanecem lá.
}

linux.window.takeoutphotos.recap.suppressed = { $count ->
    [one] { $display } foto escolhida já tinha sido removida do seu diário e continuou de fora.
    [many] { $display } de fotos escolhidas já tinham sido removidas do seu diário e continuaram de fora.
   *[other] { $display } fotos escolhidas já tinham sido removidas do seu diário e continuaram de fora.
}

linux.window.takeoutphotos.review.body = a análise terminou. revise as fotos escolhidas, o intervalo de datas e os detalhes no seu diário antes de qualquer coisa entrar. a sua exportação continua onde está.

linux.window.takeoutphotos.review.bodyresuming = a nova análise da sua exportação sem alterações terminou. confirme no seu diário para importar as fotos restantes. a sua exportação continua onde está.

linux.window.takeoutphotos.review.heading = pronto para revisar no seu diário

linux.window.takeoutphotos.review.headingresuming = pronto para confirmar no seu diário

linux.window.takeoutphotos.scan.localdetail = lendo os detalhes das fotos e comparando as datas localmente. nenhuma foto importada ainda.

linux.window.takeoutphotos.scan.localheading = analisando a sua exportação no próprio lugar…

linux.window.takeoutphotos.scan.partcounter = parte { $done } de { $total }

linux.window.takeoutphotos.scan.photoschecked = { $count ->
    [one] { $display } foto verificada
    [many] { $display } de fotos verificadas
   *[other] { $display } fotos verificadas
}

linux.window.takeoutphotos.scan.photosfound = { $count ->
    [one] { $display } foto encontrada
    [many] { $display } de fotos encontradas
   *[other] { $display } fotos encontradas
}

linux.window.takeoutphotos.scan.selectingdetail = o seu diário está escolhendo quais fotos pertencem aos seus dias a partir desses detalhes. nenhuma foto importada ainda.

linux.window.takeoutphotos.scan.selectingheading = escolhendo fotos memoráveis com o seu diário…

linux.window.takeoutphotos.scan.unreadableskipped = { $count ->
    [one] { $display } item ilegível ignorado
    [many] { $display } de itens ilegíveis ignorados
   *[other] { $display } itens ilegíveis ignorados
}

linux.window.takeoutphotos.scan.unsupportedskipped = { $count ->
    [one] { $display } foto em formato não aceito ignorada
    [many] { $display } de fotos em formatos não aceitos ignoradas
   *[other] { $display } fotos em formatos não aceitos ignoradas
}

linux.window.takeoutphotos.tile.attention = fotos do Google Takeout · abra a importação para ver o motivo

linux.window.takeoutphotos.tile.paused = fotos do Google Takeout

linux.window.takeoutphotos.tile.review = revisar fotos do Google Takeout

linux.window.takeoutphotos.tile.scanning = fotos do Google Takeout

linux.window.takeoutphotos.tile.scanningword = analisando

linux.window.takeoutphotos.tile.sending = { $count ->
    [one] { $doneDisplay } de { $totalDisplay } foto do Google Takeout
    [many] { $doneDisplay } de { $totalDisplay } de fotos do Google Takeout
   *[other] { $doneDisplay } de { $totalDisplay } fotos do Google Takeout
}

linux.window.takeoutphotos.transfer.arrived = { $count ->
    [one] { $display } foto chegou ao seu diário.
    [many] { $display } de fotos chegaram ao seu diário.
   *[other] { $display } fotos chegaram ao seu diário.
}

linux.window.takeoutphotos.transfer.availability = as fotos que o seu diário guardar aparecem nos dias delas depois que o seu diário as descrever.

linux.window.takeoutphotos.transfer.heading = importando as fotos escolhidas…

linux.window.takeoutphotos.transfer.linked = { $count ->
    [one] { $display } foto correspondeu a uma foto que já está no seu diário e foi ligada sem adicionar outra cópia.
    [many] { $display } de fotos corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
   *[other] { $display } fotos corresponderam a fotos que já estão no seu diário e foram ligadas sem adicionar outra cópia.
}

linux.window.takeoutphotos.transfer.progressarrived = { $count ->
    [one] { $doneDisplay } de { $totalDisplay } foto chegou ao seu diário
    [many] { $doneDisplay } de { $totalDisplay } de fotos chegaram ao seu diário
   *[other] { $doneDisplay } de { $totalDisplay } fotos chegaram ao seu diário
}

linux.window.takeoutphotos.transfer.progressfinished = { $count ->
    [one] { $doneDisplay } de { $totalDisplay } foto escolhida concluída
    [many] { $doneDisplay } de { $totalDisplay } de fotos escolhidas concluídas
   *[other] { $doneDisplay } de { $totalDisplay } fotos escolhidas concluídas
}

linux.window.takeoutphotos.transfer.tgznote = lendo localmente as fotos escolhidas do seu arquivo compactado TGZ.

linux.window.takeoutphotos.transfer.unreadableskipped = { $count ->
    [one] { $display } item ilegível foi ignorado durante a análise.
    [many] { $display } de itens ilegíveis foram ignorados durante a análise.
   *[other] { $display } itens ilegíveis foram ignorados durante a análise.
}

linux.window.takeoutphotos.transfer.unsupportedskipped = { $count ->
    [one] { $display } foto em formato não aceito foi ignorada durante a análise.
    [many] { $display } de fotos em formatos não aceitos foram ignoradas durante a análise.
   *[other] { $display } fotos em formatos não aceitos foram ignoradas durante a análise.
}

linux.window.takeoutphotos.unsupported.body = o seu diário precisa de uma atualização para escolher fotos de uma análise do Google Takeout no próprio lugar. a sua exportação continua onde está e não é copiada.

linux.window.takeoutphotos.unsupported.heading = atualize o seu diário para importar fotos do Google Takeout

linux.window.technicaldetails = detalhes técnicos

linux.window.terminal = terminal


linux.window.terminalrestarting = a recepção do terminal não conseguiu continuar em execução. escolha tentar novamente.

linux.window.terminaltmuxmissing = não foi possível encontrar { $literal1 } neste computador. instale { $literal1 } e depois escolha tentar novamente.

linux.window.terminalwaitinglegacy = o solstone for { $literal1 } ainda está instalado. execute { $literal2 } terminal on em um terminal para transferi-lo para este app.

linux.window.thecopyisalreadygonesothis = a cópia já não está aqui, então isto só a tira daqui.

linux.window.thiscomputer = este computador

linux.window.thisremovesthecopyonthisdevice = isto remove a cópia neste dispositivo. o seu diário ainda pode importar a cópia que ele já tem.

linux.window.thisremovesthecopyonthisdevice.v558a0c4f = isto remove a cópia neste dispositivo, então ela não vai chegar ao seu diário.

linux.window.trying = tentando…

linux.window.trynow = tentar agora

linux.window.updates = atualizações

linux.window.whatiswaiting = o que aguarda

linux.window.wontstartatlogin = o app solstone não inicia quando você entra na sessão deste computador. enquanto não está em execução, não recebe nada, nem o terminal.

linux.window.yourjournal = seu diário

linux.window.yourjournal.vc43fd4d5 = seu · diário

linux.cli.cachedays = { $count ->
    [one] ao longo de { $count } dia
    [many] ao longo de { $count } de dias
   *[other] ao longo de { $count } dias
    }

linux.cli.cachesegments = { $count ->
    [one] { $count } segmento
    [many] { $count } de segmentos
   *[other] { $count } segmentos
    }

linux.cli.cachesummary = { $ws1 }{ $segments } { $days }, { $size } MB

linux.cli.incompletesegments = { $count ->
    [one] { $ws1 }{ $count } segmento incompleto
    [many] { $ws1 }{ $count } de segmentos incompletos
   *[other] { $ws1 }{ $count } segmentos incompletos
    }

linux.copy.notesprogress = { $count ->
    [one] { $sent } de { $found } nota no seu diário
    [many] { $sent } de { $found } de notas no seu diário
   *[other] { $sent } de { $found } notas no seu diário
    }

linux.copy.screenshotsprogress = { $count ->
    [one] { $done } de { $total } captura de tela no seu diário
    [many] { $done } de { $total } de capturas de tela no seu diário
   *[other] { $done } de { $total } capturas de tela no seu diário
    }

linux.doctor.failedcount = { $count ->
    [one] { $count } falhou
    [many] { $count } falharam
   *[other] { $count } falharam
    }

linux.doctor.gstreamerelements = { $count ->
    [one] elemento de { $literal1 } { $elements } ausente; instale os pacotes de plugins { $literal2 } e good/base
    [many] elementos de { $literal1 } { $elements } ausentes; instale os pacotes de plugins { $literal2 } e good/base
   *[other] elementos de { $literal1 } { $elements } ausentes; instale os pacotes de plugins { $literal2 } e good/base
    }

linux.doctor.summary = { $ws1 }doctor: 10 verificações, { $failed }, { $warnings }

linux.doctor.warningcount = { $count ->
    [one] { $count } aviso
    [many] { $count } de avisos
   *[other] { $count } avisos
    }

linux.folders.estdays = { $count ->
    [one] { $display } dia
    [many] { $display } de dias
   *[other] { $display } dias
    }

linux.folders.estsegments = { $count ->
    [one] ~{ $display } segmento
    [many] ~{ $display } de segmentos
   *[other] ~{ $display } segmentos
    }

linux.folders.estthoughts = { $count ->
    [one] ~{ $display } pensamento
    [many] ~{ $display } de pensamentos
   *[other] ~{ $display } pensamentos
    }

linux.folders.oncount = { $count ->
    [one] { $count } ativada
    [many] { $count } ativadas
   *[other] { $count } ativadas
    }

linux.folders.pageprogresscount = { $count ->
    [one] { $done } de { $total } item no seu diário
    [many] { $done } de { $total } de itens no seu diário
   *[other] { $done } de { $total } itens no seu diário
    }

linux.folders.pausedcount = { $count ->
    [one] { $count } em pausa
    [many] { $count } em pausa
   *[other] { $count } em pausa
    }

linux.folders.previewcontentcount = { $count ->
    [one] { $display } arquivo com conteúdo ({ $size })
    [many] { $display } de arquivos com conteúdo ({ $size })
   *[other] { $display } arquivos com conteúdo ({ $size })
    }

linux.folders.previewmetacount = { $count ->
    [one] { $display } outro arquivo (só detalhes)
    [many] { $display } de outros arquivos (só detalhes)
   *[other] { $display } outros arquivos (só detalhes)
    }

linux.folders.previewspancount = { $count ->
    [one] { $display } item · { $start } a { $end }
    [many] { $display } de itens · { $start } a { $end }
   *[other] { $display } itens · { $start } a { $end }
    }

linux.folders.tileprogresscount = { $count ->
    [one] { $folder } · { $display } de { $total } no seu diário
    [many] { $folder } · { $display } de { $total } no seu diário
   *[other] { $folder } · { $display } de { $total } no seu diário
    }

linux.home.allpausedcount = { $count ->
    [one] em pausa ({ $display })
    [many] em pausa ({ $display })
   *[other] em pausa ({ $display })
    }

linux.home.allrunningcount = { $count ->
    [one] em execução silenciosa ({ $display })
    [many] em execução silenciosa ({ $display })
   *[other] em execução silenciosa ({ $display })
    }

linux.home.pausedcount = { $count ->
    [one] { $display } em pausa
    [many] { $display } em pausa
   *[other] { $display } em pausa
    }

linux.home.runningcount = { $count ->
    [one] { $display } em execução silenciosa
    [many] { $display } em execução silenciosa
   *[other] { $display } em execução silenciosa
    }

linux.home.runningpausedpair = { $running }, { $paused }

linux.import.filecount = { $count ->
    [one] { $count } arquivo
    [many] { $count } de arquivos
   *[other] { $count } arquivos
    }

linux.import.progressqueued = { $count ->
    [one] { $sent } de { $total } · mais { $count } aguardando
    [many] { $sent } de { $total } · mais { $count } aguardando
   *[other] { $sent } de { $total } · mais { $count } aguardando
    }

linux.import.readyinjournalcount = { $count ->
    [one] { $count } pronta no seu diário
    [many] { $count } prontas no seu diário
   *[other] { $count } prontas no seu diário
    }

linux.import.reviewcount = { $count ->
    [one] { $count } pronta para revisar
    [many] { $count } prontas para revisar
   *[other] { $count } prontas para revisar
    }

linux.import.waitingcount = { $count ->
    [one] { $count } aguardando
    [many] { $count } aguardando
   *[other] { $count } aguardando
    }

linux.panel.pausedforminutes = { $count ->
    [one] em pausa por { $count } minuto. execute { $literal1 } resume para encerrar antes.
    [many] em pausa por { $count } de minutos. execute { $literal1 } resume para encerrar antes.
   *[other] em pausa por { $count } minutos. execute { $literal1 } resume para encerrar antes.
    }

linux.pill.syncingcount = { $count ->
    [one] { $count } sincronizando
    [many] { $count } sincronizando
   *[other] { $count } sincronizando
    }

linux.pill.waitingcount = { $count ->
    [one] { $count } aguardando
    [many] { $count } aguardando
   *[other] { $count } aguardando
    }

linux.shell.pauseminutesleft = { $count ->
    [one] em pausa, { $count } min restante
    [many] em pausa, { $count } min restantes
   *[other] em pausa, { $count } min restantes
    }

linux.status.heldoldestdays = { $count ->
    [one] mais antigo: { $count } d
    [many] mais antigo: { $count } d
   *[other] mais antigo: { $count } d
    }

linux.status.heldsegments = { $count ->
    [one] Retido: { $count } segmento não enviado
    [many] Retidos: { $count } de segmentos não enviados
   *[other] Retidos: { $count } segmentos não enviados
    }

linux.status.heldsummary = { $held }, { $oldest }

linux.terminal.control.oldsegmentsheldcount = { $count ->
    [one] { $ws1 }{ $count } segmento antigo retido
    [many] { $ws1 }{ $count } de segmentos antigos retidos
   *[other] { $ws1 }{ $count } segmentos antigos retidos
    }

linux.terminal.control.segmentsheldcount = { $count ->
    [one] { $ws1 }{ $count } segmento retido
    [many] { $ws1 }{ $count } de segmentos retidos
   *[other] { $ws1 }{ $count } segmentos retidos
    }

linux.terminal.control.segmentsunfinishedcount = { $count ->
    [one] { $ws1 }{ $count } segmento não concluído aguardando o terminal executar de novo
    [many] { $ws1 }{ $count } de segmentos não concluídos aguardando o terminal executar de novo
   *[other] { $ws1 }{ $count } segmentos não concluídos aguardando o terminal executar de novo
    }

linux.terminal.control.segmentswaitingcount = { $count ->
    [one] { $ws1 }{ $count } segmento aguardando envio
    [many] { $ws1 }{ $count } de segmentos aguardando envio
   *[other] { $ws1 }{ $count } segmentos aguardando envio
    }

linux.terminal.control.tmuxsegmentscount = { $count ->
    [one] { $ws1 }{ $count } segmento do solstone for { $literal2 } aguardando envio
    [many] { $ws1 }{ $count } de segmentos do solstone for { $literal2 } aguardando envio
   *[other] { $ws1 }{ $count } segmentos do solstone for { $literal2 } aguardando envio
    }

linux.tray.connectedwaitingcount = { $count ->
    [one] conectado · { $count } aguardando
    [many] conectado · { $count } aguardando
   *[other] conectado · { $count } aguardando
    }

linux.tray.offlinewaitingcount = { $count ->
    [one] offline · { $count } aguardando
    [many] offline · { $count } aguardando
   *[other] offline · { $count } aguardando
    }

linux.folders.overlapfact.folder = se sobrepõe à sua pasta { $name }.

linux.folders.overlapfact.obsidian = se sobrepõe ao seu cofre do Obsidian ({ $name }).

linux.folders.overlapfact.screenshots = se sobrepõe à sua pasta de capturas de tela ({ $name }).

linux.folders.overlapheading.folder = esta pasta se sobrepõe à sua pasta { $name }.

linux.folders.overlapheading.obsidian = esta pasta se sobrepõe ao seu cofre do Obsidian ({ $name }).

linux.folders.overlapheading.screenshots = esta pasta se sobrepõe à sua pasta de capturas de tela ({ $name }).

linux.state.terminalrunning = em execução

linux.terminal.control.couldntusefolder = { $ws1 }não foi possível usar a pasta { $folder }: não foi possível ler algo nela

linux.terminal.control.finishing = concluindo

linux.terminal.control.newterminalhistory = { $ws1 }novo histórico de terminal a partir daqui, e o que já está no seu diário permanece

linux.terminal.reason.differentjournal = o app antigo usava outro diário

linux.terminal.reason.forbidden = o diário não permitiu

linux.terminal.reason.httpstatus = o diário retornou um erro

linux.terminal.reason.journaltooold = a versão do diário é antiga demais

linux.terminal.reason.journalunreachable = diário inacessível

linux.terminal.reason.nooldpairing = nenhum pareamento antigo encontrado

linux.terminal.reason.operationconflict = duas solicitações em conflito

linux.terminal.reason.other = vai tentar novamente

linux.terminal.reason.paireddevicenotfound = o pareamento antigo não foi encontrado

linux.terminal.reason.protocolunsupported = o diário precisa de uma atualização

linux.terminal.reason.replayforbidden = essa solicitação já foi usada

linux.terminal.reason.requestinvalid = a solicitação não foi aceita

linux.terminal.reason.selfreplacement = o app antigo tem o mesmo pareamento

linux.terminal.reason.targetconflict = o pareamento antigo já foi substituído

linux.terminal.reason.twooldpairings = mais de um pareamento antigo encontrado

linux.terminal.state.stoppedbyitself = o mecanismo parou sozinho

linux.terminal.takeover.stillrunning = o solstone for { $literal1 } ainda está em execução.

linux.terminal.takeover.stillstopping = o solstone for { $literal1 } ainda está parando.

linux.terminal.takeover.wouldnotstop = o solstone for { $literal1 } não quis parar.

linux.copy.markunavailablesecond = indisponível

linux.window.available = disponível

linux.service.keepsrunningafterlogout = o app solstone continua em execução depois que você sai da sessão e inicia quando este computador liga. para isso, ele ativou o lingering na sua conta, então seus outros serviços em segundo plano também continuam em execução. para desativar o lingering: { $literal1 }

linux.service.stopsafterlogout = o app solstone para quando você sai da sessão deste computador e, depois de reiniciar, fica desativado até você entrar na sessão. para mantê-lo em execução: { $literal1 }

linux.window.exitfullscreen = sair da tela cheia

linux.technical.delete = excluir

linux.shell.lateafternoon = boa tarde

linux.doctor.label.windows = janelas do app

linux.doctor.windows.ok = as verificações do glow, dos tiles e da janela do diário passaram

linux.doctor.windows.other = o doctor não conseguiu saber se o glow, os tiles e a janela do diário podem abrir. para ajuda, visite { $url }

linux.doctor.windows.otherjournal = o doctor não conseguiu saber se a janela do diário pode abrir. para ajuda, visite { $url }

linux.doctor.windows.othertiles = o doctor não conseguiu saber se o glow e os tiles podem abrir. para ajuda, visite { $url }

linux.glow.state.cantopenhere = o glow ainda não pode abrir neste computador. veja como corrigir

linux.pill.refusedwaitingcount = { $count ->
    [one] parear de novo · { $count } aguardando
    [many] parear de novo · { $count } aguardando
   *[other] parear de novo · { $count } aguardando
    }

linux.service.loginstartunchangeddetail = não foi possível mudar a opção abrir ao entrar: { $error }. verifique com { $literal1 } ou visite { $literal2 }.

linux.terminal.control.couldntusefoldererror = { $ws1 }não foi possível usar { $folder }: { $error } (detalhes em { $record }; ajuda: { $literal1 })

linux.terminal.reason.httpstatuscode = o diário retornou erro { $code }

linux.terminal.reason.unknowncode = motivo desconhecido ({ $code })

linux.welcome.saveretrying = este dispositivo não conseguiu salvar sua escolha ainda. enquanto o app solstone estiver em execução, sua escolha continua valendo e o app continua tentando salvá-la.

linux.window.keptpartial = { $size } (parcial)

linux.windows.blocked = o app não conseguiu iniciar o sandbox que mantém o conteúdo web separado do resto do app. no app solstone, abra "seu diário" e escolha "verificar o estado" para ver as opções.

linux.windows.cantopen = a janela do diário, o glow e os tiles não podem abrir agora.

linux.windows.fix = para corrigir, execute isto em um terminal:

linux.windows.glowandtiles = o glow e os tiles não podem abrir agora.

linux.windows.journalonly = seu diário não pode abrir na própria janela agora.

linux.windows.missing = faltando neste computador: { $names }

linux.windows.notice = o glow e os tiles não podem abrir agora. abra "seu diário" no app solstone ou execute { $command } em um terminal para ver detalhes.

linux.windows.unknownpackage = para corrigir, use seu gerenciador de pacotes para instalar os pacotes que incluem o que está faltando.

linux.cli.autofailed = o app não conseguiu confirmar suas configurações de atualização automática. entre na sua sessão da área de trabalho e execute solstone-linux update --automatic status. para ajuda, visite support.solstone.app.

linux.cli.autoinactive = as atualizações automáticas estão ativadas, mas a verificação diária não está programada. para configurar de novo, execute solstone-linux update --automatic on em um terminal.

linux.cli.automatic = verificar ou alterar as atualizações automáticas do app instalado separadamente

linux.cli.autooff = as atualizações automáticas estão desativadas. para ativá-las, execute solstone-linux update --automatic on em um terminal.

linux.cli.autoon = as atualizações automáticas estão ativadas. o app verifica uma vez por dia. para desativá-las, execute solstone-linux update --automatic off em um terminal.

linux.cli.autopaused = as atualizações automáticas entraram em pausa após duas tentativas com falha. para retomar as verificações diárias, execute solstone-linux update --automatic on em um terminal.

linux.cli.autounavailable = este comando funciona quando o instalador solstone configurou apenas o app na sua pasta pessoal. se ele também configurou seu diário, execute solstone update --automatic status.

linux.windows.approve = pedir aprovação

linux.windows.cancelled = a configuração foi cancelada. você pode tentar novamente aqui mais tarde.

linux.windows.checking = verificando as janelas…

linux.windows.damaged = o app não conseguiu verificar os próprios arquivos de configuração. atualize o app solstone e tente novamente. para ajuda, visite support.solstone.app.

linux.windows.failed = o app não conseguiu concluir a configuração. escolha "verificar o estado" para tentar novamente. para ajuda, visite support.solstone.app.

linux.windows.incomplete = a configuração não terminou para o seu login do linux. escolha "verificar o estado" para tentar novamente.

linux.windows.inlineall = a janela do diário, o glow e os tiles não podem abrir agora.

linux.windows.inlinejournal = seu diário não pode abrir na própria janela agora.

linux.windows.missingtools = falta neste computador algo de que o app precisa para a configuração. peça ajuda a um administrador. para detalhes, visite support.solstone.app.

linux.windows.newer = este computador tem uma versão mais recente do serviço de janelas. atualize o app solstone e depois escolha "verificar o estado".

linux.windows.noadmin = o linux não conseguiu aprovação. peça ajuda a um administrador e tente novamente aqui.

linux.windows.offer = este computador precisa de permissão para manter o conteúdo web separado do resto do app. você pode continuar usando o app e abrir seu diário no navegador.

linux.windows.options = configurar janelas

linux.windows.pending = aguardando o linux concluir a configuração…

linux.windows.permission = um administrador pode permitir que o app inicie essas janelas com segurança para o seu login do linux. o linux vai pedir aprovação para executar dpkg. isso instala um serviço do sistema que verifica os arquivos assinados do app quando uma janela precisa dele.

linux.windows.ready = as janelas passaram nas verificações. escolha "abrir seu diário" ou tente o glow ou seu tile novamente.

linux.windows.remove = um administrador pode remover solstone-window-service. isso fecha as janelas que usam esse serviço para todas as pessoas neste computador.

linux.windows.servicefailed = o serviço que inicia essas janelas não passou na verificação. escolha "verificar o estado" para tentar novamente. para ajuda, visite support.solstone.app.

linux.windows.unavailable = o app não consegue configurar essas janelas neste computador agora. você ainda pode usar seu diário no navegador. para ajuda, visite support.solstone.app.

linux.windows.updates = seu app fica na sua pasta pessoal. as atualizações comuns não vão pedir de novo.

linux.windows.waiting = verificando do que essas janelas precisam…

linux.folders.software.confirmaction = importá-los

linux.folders.software.confirmbody = tudo o que estiver dentro deles e corresponder aos tipos e ao intervalo que você escolheu vai para o seu diário. podem ser milhares de arquivos, e eles permanecem lá se você desativar isto depois.

linux.folders.software.confirmtitle = importar pacotes de software?

linux.folders.software.heading = pacotes de software

linux.folders.software.leftout = pacotes de software deixados de fora

linux.folders.software.offnote = kits de ferramentas, bibliotecas de código e saída de compilação geralmente não são trabalho seu, então ficam de fora, a menos que você ative isto.

linux.folders.software.onnote = kits de ferramentas, bibliotecas de código e saída de compilação também entram, mas só o que corresponde aos tipos e ao intervalo que você escolheu.

linux.folders.software.showall = mostrar todos os { $count }

linux.folders.software.staysnote = o que já está no seu diário permanece.

linux.folders.software.toggle = importar pacotes de software

linux.home.screenlockunseen = o app não consegue saber quando sua tela está bloqueada, então bloqueá-la não interrompe a recepção da tela, da atividade da área de trabalho nem do navegador.

linux.local.home = dê um lar para as suas lembranças

linux.local.homeconnected = seu diário está conectado

linux.local.homefilling = suas lembranças estão entrando

linux.local.homeinvite = ative uma fonte quando quiser. o que entrar fica aguardando neste dispositivo até você conectar seu diário.

linux.local.homeleft = { $count ->
    [one] ainda falta { $formatted } para entrar
    [many] ainda faltam { $formatted } para entrar
   *[other] ainda faltam { $formatted } para entrar
}

linux.local.homewaiting = { $count ->
    [one] { $formatted } lembrança está aguardando o seu diário
    [many] { $formatted } de lembranças estão aguardando o seu diário
   *[other] { $formatted } lembranças estão aguardando o seu diário
}

linux.local.homewaitingline = assim que seu diário estiver conectado, o que está aguardando entra.

linux.window.takeoutphotos.setupabove = conecte seu diário em "encontrar exportações" acima para analisar fotos do Google Takeout.

linux.window.terminalbreath = o app solstone recebe apenas as suas sessões do { $literal1 } neste computador, incluindo as que você usa por { $literal2 }. tudo o que o app recebe dessas sessões entra no seu diário.

linux.window.nothingwaitingtosync = nada aguardando sincronizar
