linux.about.ageday = { $count ->
    [one] { $formatted } giorno fa
    [many] { $formatted } di giorni fa
   *[other] { $formatted } giorni fa
    }

linux.about.agehour = { $count ->
    [one] { $formatted } ora fa
    [many] { $formatted } di ore fa
   *[other] { $formatted } ore fa
    }

linux.about.ageminute = { $count ->
    [one] { $formatted } minuto fa
    [many] { $formatted } di minuti fa
   *[other] { $formatted } minuti fa
    }

linux.about.app = app desktop per linux

linux.about.block = { $app }{ $break }{ $journal }

linux.about.journal = diario

linux.about.lastseen = { $journal } · visto l'ultima volta { $age }

linux.about.now = proprio ora

linux.about.unknown = versione del diario sconosciuta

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

linux.bin.solstoneterminal.couldnotinstallsiginthandler = non è stato possibile installare il gestore di { $literal1 }: { $err }

linux.bin.solstoneterminal.couldnotinstallsigtermhandler = non è stato possibile installare il gestore di { $literal1 }: { $err }

linux.bin.solstoneterminal.executablemustbeabsolute = { $value1 }: serve un percorso assoluto per l'eseguibile

linux.bin.solstoneterminal.nothinghere = { $value1 }: niente qui

linux.bin.solstoneterminal.stillrunning = { $value1 }: ancora in esecuzione

linux.browser.status.browserconnected = browser connessi: { $value1 }

linux.browser.status.browserpagesthiscomputerwaiting = { $ws1 }pagine del browser su questo computer, in attesa di arrivare nel tuo diario: { $value1 }

linux.browser.status.chromeedge = Chrome o Edge

linux.browser.status.ifyouhaventyet = { $ws1 }se non l'hai ancora fatto, aggiungi l'estensione di solstone a { $served }: { $url }

linux.browser.status.n0kb = { $value1 } KB

linux.browser.status.n1mb = { $value1 } MB

linux.cli.agreewithoutbeingasked = accetta senza che ti venga chiesto

linux.cli.anothercopyofthesolstoneappisalreadyrunning = Un'altra copia dell'app di solstone è già in esecuzione per questo login, quindi questa non si è avviata. Ferma l'altra copia, poi riprova.

linux.cli.browserendpointisnottrusted = l'endpoint del browser non è attendibile

linux.cli.cachex = cache:{ $ws1 }{ $value1 }

linux.cli.cachexnotcreatedyet = cache:{ $ws1 }{ $value1 } (non ancora creata)

linux.cli.commandoutputexceededitsbound = l'output del comando ha superato il suo limite

linux.cli.commandtimedout = tempo scaduto per il comando

linux.cli.configupdateerrorx = errore di aggiornamento della config: { $error }

linux.cli.configx = config: { $value1 }

linux.cli.confirmyourjournalsmarkexitcodes0pairedand = conferma la marca del tuo diario.{ $ws1 }Codici di uscita:{ $ws2 }0{ $ws3 }abbinato e confermato, o già confermato{ $ws4 }1{ $ws5 }non abbinato, niente è cambiato, o nessun terminale{ $ws6 }2{ $ws7 }errore di utilizzo{ $ws8 }5{ $ws9 }trattenuto

linux.cli.couldnotdiscardthebrowserpagesx = non è stato possibile scartare le pagine del browser: { $error }

linux.cli.couldnotstartx = non è stato possibile avviare: { $error }

linux.cli.couldntkeepthatlinkforthe = non è stato possibile salvare quel link per la finestra: { $error }

linux.cli.credentialabsent = credenziale assente

linux.cli.discardfailed = non è stato possibile scartare

linux.cli.discardreplytoolarge = risposta allo scarto troppo grande

linux.cli.discardwaitingbrowserpages = scarta le pagine del browser in attesa

linux.cli.drawcursor = Disegna il cursore

linux.cli.editsettings = modifica impostazioni

linux.cli.enterapositiveinteger = Inserisci un intero positivo.

linux.cli.enteryorn = Inserisci { $literal1 } o { $literal2 }.

linux.cli.erroreditingsettingsx = Errore nella modifica delle impostazioni: { $error }

linux.cli.errorx = Errore: { $error }

linux.cli.howmanyminutestopausefordefaultuntilyouresu = Per quanti minuti mettere in pausa (predefinito: finché non riprendi)

linux.cli.installgnomeandkwinactivityhelperassets = installa i file dei componenti ausiliari per l'attività di { $command1 } e { $command2 }

linux.cli.installsystemduserservice = Installa il servizio utente di systemd

linux.cli.invaliddiscardreply = risposta di scarto non valida

linux.cli.journalversionx = versione del diario: { $version-str }

linux.cli.linkedprivatestateisalreadyinuse = Lo stato privato collegato è già in uso

linux.cli.missingexecutabledirectory = directory dell'eseguibile mancante

linux.cli.moveexistingsolstonetmuxinto = sposta un solstone esistente per { $command0 } in questa app

linux.cli.nosessionbussothereisnodesktoptosetupx = nessun bus di sessione, quindi non c'è un desktop da configurare: { $error }

linux.cli.notset = (non impostato)

linux.cli.pairthisdevicewithyourjournal = abbina questo dispositivo con il tuo diario

linux.cli.pairthisdevicewithyourjournalexitcodes0pair = abbina questo dispositivo con il tuo diario.{ $ws1 }Codici di uscita:{ $ws2 }0{ $ws3 }abbinato e confermato, o già confermato{ $ws4 }1{ $ws5 }non abbinato, niente è cambiato, o nessun terminale{ $ws6 }2{ $ws7 }errore di utilizzo{ $ws8 }5{ $ws9 }trattenuto

linux.cli.pauseintake = metti in pausa la ricezione

linux.cli.resumeintake = riprendi la ricezione

linux.cli.screenaudiodesktopactivityoff = schermo, audio e attività sul desktop: on o off

linux.cli.segmentdurationinsecondsdefault300 = Durata del segmento in secondi (predefinito: 300)

linux.cli.segmentintervalseconds = Secondi di intervallo del segmento

linux.cli.servicex = { $ws1 }servizio: { $value1 }

linux.cli.settingsboolprompt = { $label } [{ $answer }]:{ $ws1 }

linux.cli.settingsintprompt = { $label } [{ $current }]:{ $ws1 }

linux.cli.settingssavedtox = { $ws1 }Impostazioni salvate in { $value1 }

linux.cli.setupappalreadyrunning = la configurazione iniziale non è partita perché l'app di solstone è in esecuzione. prima ferma l'app di solstone, poi riprova. nessun input è stato elaborato. lo stato dell'app, la configurazione e lo stato privato sono invariati.

linux.cli.setupconfigfailed = configurazione iniziale non riuscita prima dell'abbinamento perché l'app di solstone non ha potuto aggiornare in modo sicuro la sua config.

linux.cli.setupconnectionfailed = configurazione iniziale non riuscita: l'app di solstone non è riuscita a connettersi al tuo diario.

linux.cli.setupfailedx = configurazione iniziale non riuscita: { $error }

linux.cli.setupthegnomepaneliconwherepauseandresumel = configura l'icona del pannello di { $command1 }, dove si trovano pausa e ripresa

linux.cli.showstatus = mostra lo stato

linux.cli.showwhetherterminaliswhat = mostra se il terminale è attivo e cosa sta facendo

linux.cli.showyourappandjournalversions = mostra le versioni della tua app e del tuo diario

linux.cli.startpaused = Avvia in pausa

linux.cli.startupcouldnotcontinuebecausethesolstoneapp = Non è stato possibile continuare l'avvio perché l'app di solstone non ha potuto cancellare lo stato di sincronizzazione dell'esecuzione precedente. Assicurati che l'app di solstone possa scrivere i suoi dati locali, poi riprova.

linux.cli.startupcouldnotcontinuebecausethesolstoneapp2 = Non è stato possibile continuare l'avvio perché l'app di solstone non ha potuto preparare in modo sicuro i suoi dati locali. Assicurati che l'app di solstone possa scrivere i suoi dati locali, poi riprova.

linux.cli.streamnamedefaultstohostnamederived = Nome del flusso (predefinito: derivato dall'hostname)

linux.cli.streamx = flusso: { $stream }

linux.cli.terminaloffstatus = terminal: { $command3 } o status

linux.cli.thesetakeeffectthenexttimethesolstoneappsta = Queste hanno effetto la prossima volta che l'app di solstone si avvia.

linux.cli.thesolstoneappforlinuxtakesinwhatyousharew = l'app di solstone per linux prende ciò che condividi con lei, e tutto va nel tuo diario. parte di solstone.

linux.cli.turnterminal = attiva il terminale

linux.cli.turnterminaloff = disattiva il terminale

linux.cli.uninstallsystemduserservice = Disinstalla il servizio utente di systemd

linux.cli.verifyinstallprerequisites = Verifica i prerequisiti di installazione

linux.cli.windowscopeexitedx = ambito della finestra terminato: { $status }

linux.clipboard.agentinstructions = l'app di solstone per linux (repository: { $repo })
    Fonte: { $repository }
    Leggi INSTALL.md su { $install } per la configurazione iniziale e l'architettura.
    Config: { $config_path }
    Segmenti: { $captures_dir }
    Registri: { $logs }
    Servizio: { $service }

linux.control.screenandaudioneedyourdesktopsession = schermo e audio: serve la tua sessione desktop, e nessuna è in esecuzione

linux.control.solstonefortmuxhadbeenstoppedso = { $ws1 }solstone per { $literal2 } era stato fermato, quindi il terminale resta disattivato

linux.control.terminalhistorycontinued = { $ws1 }cronologia del terminale: continuata

linux.control.terminalhistorycontinuedundertheoldpairing = { $ws1 }cronologia del terminale: continuata, sotto il vecchio abbinamento

linux.control.thesolstoneappdidnotanswerin = l'app di solstone non ha risposto in tempo; riprova tra un momento.

linux.control.thesolstoneappisntrunning = { $ws1 }l'app di solstone non è in esecuzione

linux.control.thesolstoneappisntrunningstart = l'app di solstone non è in esecuzione; avviala e riprova.

linux.control.thesolstoneappisstartingtryagain = l'app di solstone si sta avviando; riprova tra un momento

linux.control.thisneedsattentionpleasecontactsupport = { $ws1 }questo richiede attenzione: per favore contatta il supporto

linux.copy.aboutheading = informazioni su solstone

linux.copy.aboutmadeby = fatto da { $literal1 }.

linux.copy.activityonly = solo attività

linux.copy.activityroute = percorso dell'attività

linux.copy.anythingwaitingsyncstaysthis = tutto ciò che è in attesa di sincronizzazione resta su questo computer. per vedere cosa fare, esegui: { $literal1 }

linux.copy.anythingwaitingtosyncstaysonthiscomputerthe = ciò che è in attesa di sincronizzazione resta su questo computer. l'app di solstone riproverà quando potrà connettersi al tuo diario.

linux.copy.appsleftoutofdesktopactivity = app lasciate fuori dall'attività sul desktop

linux.copy.appversion = versione dell'app

linux.copy.attentioncount = { $count ->
    [one] { $formatted } richiede attenzione
    [many] { $formatted } richiedono attenzione
   *[other] { $formatted } richiedono attenzione
    }

linux.copy.audio = audio

linux.copy.audiointakecancontinue = la ricezione audio può continuare.

linux.copy.availablelogsareshownbelowcheckthenotesforg = qui sotto trovi i registri disponibili. controlla nelle note se manca qualcosa prima di salvare una copia.

linux.copy.cancelpairing = annulla l'abbinamento

linux.copy.checkingstatus = controllo dello stato in corso…

linux.copy.checkstatus = controlla lo stato

linux.copy.choose = scegli

linux.copy.choosefolder = scegli una cartella

linux.copy.choosefolder.v4cba918b = scegli una cartella…

linux.copy.chooseobsidianvault = scegli il tuo vault { $literal1 }

linux.copy.configfile = file di configurazione

linux.copy.confirming = conferma in corso…

linux.copy.confirmyourjournalsmark = conferma la marca del tuo diario

linux.copy.connected = connesso a

linux.copy.connecting = connessione in corso…

linux.copy.connectjournal = connettiti al tuo diario

linux.copy.copysaved = copia salvata.

linux.copy.couldntcheckwhetherallyoursettingsweresaved = non è stato possibile controllare se tutte le tue impostazioni sono state salvate. leggile di nuovo prima di riprovare.

linux.copy.couldntcheckwhetherintakepausedcheckstatusbe = non è stato possibile controllare se la ricezione è stata messa in pausa. controlla lo stato prima di riprovare.

linux.copy.couldntcheckwhetherintakeresumedcheckstatusb = non è stato possibile controllare se la ricezione è stata ripresa. controlla lo stato prima di riprovare.

linux.copy.couldntcheckwhetherpairingfinishedcheckstatus = non è stato possibile controllare se l'abbinamento è terminato. controlla lo stato prima di riprovare.

linux.copy.couldntopenthatlinkvisitsupportsolstoneappo = non è stato possibile aprire quel link. visita { $literal1 } o scrivi a { $literal2 }.

linux.copy.couldntopenthesolstonewindow = non è stato possibile aprire la finestra di solstone

linux.copy.couldntopenthesolstonewindowopenxfordetails = non è stato possibile aprire la finestra di solstone. apri { $path } per i dettagli.

linux.copy.couldntopenyourbrowsertryagainoropenyourjo = non è stato possibile aprire il tuo browser. riprova, o apri il tuo diario dal suo indirizzo abituale.

linux.copy.couldntpauseintaketryagain = non è stato possibile mettere in pausa la ricezione. riprova.

linux.copy.couldntreadthelogfilestryagain = non è stato possibile leggere i file di registro. riprova.

linux.copy.couldntreadthelogstryagain = non è stato possibile leggere i registri. riprova.

linux.copy.couldntreadthesolstoneappsstatuscheckwhethe = non è stato possibile leggere lo stato dell'app di solstone. controlla se è in esecuzione, poi riprova.

linux.copy.couldntreadyoursettingstryagainbeforemaking = non è stato possibile leggere le tue impostazioni. riprova prima di apportare modifiche.

linux.copy.couldntrestartthesolstoneappcheckthedetails = non è stato possibile riavviare l'app di solstone. controlla i dettagli, poi riprova.

linux.copy.couldntresumeintaketryagain = non è stato possibile riprendere la ricezione. riprova.

linux.copy.couldntsaveactivityintaketryagain = non è stato possibile salvare la ricezione dell'attività. riprova.

linux.copy.couldntsaveallyoursettingsyoureditsarestill = non è stato possibile salvare tutte le tue impostazioni. le tue modifiche sono ancora qui. riprova.

linux.copy.couldntsavethecopytrysavingtoanotherfolder = non è stato possibile salvare la copia. prova a salvarla in un'altra cartella.

linux.copy.couldntsaveyouranswertryagain = non è stato possibile salvare la tua risposta. riprova.

linux.copy.couldntsaveyoursettingscheckthedetailsthent = non è stato possibile salvare le tue impostazioni. controlla i dettagli, poi riprova.

linux.copy.couldntstartthesolstoneappcheckthedetailsth = non è stato possibile avviare l'app di solstone. controlla i dettagli, poi riprova.

linux.copy.couldntverify = non è stato possibile verificare

linux.copy.couldntverifyjournalso = impossibile verificare il tuo diario. non è stata stabilita alcuna connessione. riprova o incolla un link di abbinamento.

linux.copy.couldntworkoutthismarksotheresnothingtoco = non è stato possibile determinare questa marca, quindi non c'è niente da confrontare. il tuo abbinamento attuale resta in uso.

linux.copy.couldntworkoutyourjournalsmarksotheresnot = non è stato possibile determinare la marca di quel diario, quindi non c'è niente da confrontare. ottieni un nuovo link di abbinamento dal tuo diario, poi riprova.

linux.copy.countwaitingsync = { $count } in attesa di sincronizzazione

linux.copy.d1 = quando è attivo, l'app di solstone prende gli screenshot che fai su questo computer. il tuo diario conserva ciascuno con il minuto in cui l'hai fatto.

linux.copy.d10 = alcuni strumenti per gli screenshot salvano solo quando glielo chiedi, e uno screenshot che non è salvato non entra.

linux.copy.d15 = altre informazioni

linux.copy.d8 = non è stato possibile trovare una cartella Screenshots su questo computer. scegli la cartella in cui si salvano i tuoi screenshot.

linux.copy.d8pickertitle = scegli la cartella in cui si salvano i tuoi screenshot

linux.copy.desktopactivity = attività sul desktop

linux.copy.desktopactivityisonwheneverthesolstoneapptak = l'attività sul desktop è attiva mentre l'app di solstone prende lo schermo. la pausa vale per entrambi. l'app di solstone prende ciò che condividi con lei: l'app usata, il titolo della finestra, gli indirizzi web e il tempo di attività o inattività. tutto va nel tuo diario.

linux.copy.doesthismatchyourjournal = corrisponde al tuo diario?

linux.copy.drawcursor = disegna il cursore

linux.copy.enterawholenumbergreaterthan0 = inserisci un numero intero maggiore di 0.

linux.copy.foundjournalthiscomputer = trovato il tuo diario su questo computer

linux.copy.from = da { $folder }

linux.copy.getafreshlink = ottieni un nuovo link

linux.copy.gethelp = ottieni aiuto

linux.copy.healthdetails = dettagli dello stato

linux.copy.help = aiuto

linux.copy.helpreport = segnala un problema

linux.copy.intake = ricezione

linux.copy.intakeisntrunning = la ricezione è inattiva.

linux.copy.intakeispauseduntilyouresume = la ricezione è in pausa finché non riprendi.

linux.copy.intakeisrunning = la ricezione è attiva.

linux.copy.journal = diario

linux.copy.journal3 = il tuo diario

linux.copy.journaldetails = dettagli del diario

linux.copy.journallinkinvalidbody = copia il link completo dalla tua chat e aprilo di nuovo.

linux.copy.journallinkinvalidtitle = questo link del diario non è valido.

linux.copy.journalneedsupdatebeforeit = il tuo diario deve essere aggiornato per poter ricevere queste note. sono in attesa su questo computer.

linux.copy.journalsetupaction = configura un diario su questo computer

linux.copy.journalsetupfailed = non è stato possibile preparare il tuo diario. esegui { $literal1 } in un terminale per vedere cosa richiede attenzione.

linux.copy.journalsetupinbrowser = termina la configurazione iniziale nel tuo browser.

linux.copy.journalsetupinstall = installa il diario

linux.copy.journalsetupnotinstalled = il diario non è ancora installato su questo computer.

linux.copy.journalsetupopenfailed = il tuo diario è stato preparato, ma il browser non si è aperto. esegui { $literal1 } in un terminale per terminare la configurazione iniziale.

linux.copy.journalsetuppreparing = preparazione del tuo diario in corso…

linux.copy.keepdesktopactivityonwhilepaused = tieni l'attività sul desktop attiva durante la pausa

linux.copy.lastchecked = ultimo controllo

linux.copy.lastdelivery = ultima consegna

linux.copy.lastdeliveryvalue = ultima consegna: { $value }

linux.copy.linuxdoesnotclassifyprivatewindows = linux non classifica le finestre private.

linux.copy.mark = marca

linux.copy.markunavailable = marca non disponibile

linux.copy.moveit = spostalo

linux.copy.movesolstonetmux = spostare solstone per { $literal1 } in questa app?

linux.copy.needahandreachahumanwerehappytohelp = ti serve una mano? contattaci. siamo felici di aiutarti.

linux.copy.needattention = richiedono attenzione

linux.copy.needsattention = richiede attenzione

linux.copy.newpairingcancelled = nuovo abbinamento annullato

linux.copy.newpairingcancelledyourcurrentpairingstaysin = nuovo abbinamento annullato. il tuo abbinamento attuale resta in uso.

linux.copy.nologfilesareavailableyettryagainafterusing = non ci sono ancora file di registro. riprova dopo aver usato l'app.

linux.copy.norecentlogsareavailableyettryagainafterusi = non ci sono ancora registri recenti. riprova dopo aver usato l'app.

linux.copy.notpresented = non · presentata

linux.copy.nothingthiscomputerhaskept = niente di ciò che questo computer ha tenuto è andato a quel diario tramite questo link. potresti aver incollato il link sbagliato, o qualcosa non va. ottieni un nuovo link di abbinamento dal tuo diario e riprova, o scrivi a { $literal1 } e ti aiuteremo.

linux.copy.nothingwaitinggoesintoyourjournaluntilyoudo = finché non confermi, niente di ciò che è in attesa va nel tuo diario.

linux.copy.notpaired = non abbinato

linux.copy.notreachingyourjournalrightnow = non si connette al tuo diario in questo momento

linux.copy.notthisdevice = non su questo dispositivo

linux.copy.notyet = non ancora

linux.copy.obsidian = { $literal1 }

linux.copy.obsidianwarning = il tuo diario ha già un vault chiamato { $vault } da un altro dispositivo. se continui, le modifiche di entrambi i dispositivi vanno nel tuo diario.

linux.copy.obsidianwarningdate = il tuo diario ha già un vault chiamato { $vault } da un altro dispositivo, aggiornato l'ultima volta { $date }. se continui, le modifiche di entrambi i dispositivi vanno nel tuo diario.

linux.copy.obsidianwarningdevice = il tuo diario ha già un vault chiamato { $vault } da { $device }. se continui, le modifiche di entrambi i dispositivi vanno nel tuo diario.

linux.copy.obsidianwarningdevicedate = il tuo diario ha già un vault chiamato { $vault } da { $device }, aggiornato l'ultima volta { $date }. se continui, le modifiche di entrambi i dispositivi vanno nel tuo diario.

linux.copy.off = disattivato

linux.copy.offmeansnonethreegoes = disattivato significa che nessuno dei tre va nel tuo diario, qualunque cosa stia facendo il tuo desktop.

linux.copy.ofinyourjournal = { $done } di { $total } nel tuo diario

linux.copy.omittedbytes = { $count ->
    [one] { $break }[omesso { $formatted } byte]{ $break }
    [many] { $break }[omessi { $formatted } di byte]{ $break }
   *[other] { $break }[omessi { $formatted } byte]{ $break }
    }

linux.copy.on = attivo

linux.copy.openthenetworkappinyourjournalandgetapairi = apri la vista rete nel tuo diario per un link di abbinamento.

linux.copy.openyourjournal = apri il tuo diario

linux.copy.otherfilesinstaywheretheyare = gli altri file in { $folder } restano dove sono.

linux.copy.pairadevice = abbina un dispositivo

linux.copy.pairagain = abbina di nuovo

linux.copy.pairing = abbinamento in corso…

linux.copy.pairingcancelledgetafreshpairinglinkfromyour = abbinamento annullato. ottieni un nuovo link di abbinamento dal tuo diario quando vuoi.

linux.copy.pairingdidntgothroughgetanewpairinglinkfro = l'abbinamento non è riuscito. ottieni un nuovo link di abbinamento dal tuo diario e riprova.

linux.copy.pairinglink = link di abbinamento

linux.copy.partthisvaultcant = una parte di questo vault non si può leggere. controlla i permessi delle cartelle al suo interno. il resto del vault continua ad andare nel tuo diario.

linux.copy.pasteapairinglinkfromyourjournal = incolla un link di abbinamento dal tuo diario.

linux.copy.pastepairinglink = incolla il link di abbinamento

linux.copy.pause = pausa

linux.copy.paused = in pausa

linux.copy.pausing = pausa in corso…

linux.copy.quit = esci da solstone

linux.copy.quitfailed = non è stato possibile fermare l'app di solstone. riprova.

linux.copy.readinglogs = lettura dei registri in corso…

linux.copy.readrecentlogs = leggi i registri recenti

linux.copy.readsettingsagain = leggi di nuovo le impostazioni

linux.copy.readthelogsbelowthenchoosewhethertosaveaco = leggi i registri sotto, poi scegli se salvare una copia.

linux.copy.readthesolstoneappsrecentlogsbeforesavinga = leggi i registri recenti dell'app di solstone prima di salvare una copia per un rapporto di supporto. niente viene inviato da qui.

linux.copy.recentlogs = registri recenti

linux.copy.restarting = riavvio in corso…

linux.copy.restartneeded = riavvio necessario

linux.copy.restartthesolstoneapp = riavvia l'app di solstone

linux.copy.resume = riprendi

linux.copy.resuming = ripresa in corso…

linux.copy.s1 = screenshot

linux.copy.s10counting = controllo in corso…

linux.copy.s10today = inizia da oggi

linux.copy.s11 = scegli da quando iniziare, poi importa gli screenshot.

linux.copy.s12 = non è stato possibile contare i tuoi screenshot.

linux.copy.s14 = uno screenshot già nel tuo diario resta lì se lo elimini dalla cartella.

linux.copy.s15 = ciò che è già nel tuo diario resta quando metti in pausa o disattivi questo.

linux.copy.s16computer = gli screenshot che fai durante la pausa non arrivano nel tuo diario.

linux.copy.s17 = gli screenshot già nel tuo diario non vengono importati di nuovo.

linux.copy.s19 = in attesa di invio al tuo diario

linux.copy.s21 = in attesa di un aggiornamento del diario. i tuoi screenshot aspettano su questo computer.

linux.copy.s22 = cartella

linux.copy.s23 = arriva solo ciò che l'app di solstone riconosce come screenshot.

linux.copy.s7 = da prima di oggi

linux.copy.s9 = vedrai quanti screenshot ci sono prima che ne arrivi qualcuno.

linux.copy.saveacopy = salva una copia…

linux.copy.savesettings = salva le impostazioni

linux.copy.saving = salvataggio in corso…

linux.copy.savingcopy = salvataggio della copia in corso…

linux.copy.savingwritesexactlythepreviewabove = verrà salvato esattamente ciò che vedi qui sopra.

linux.copy.screen = schermo

linux.copy.screenandaudioarepauseduntilyouresumedesktop = lo schermo e l'audio sono in pausa finché non riprendi. l'attività sul desktop continua.

linux.copy.screenandaudiostillpausedesktopactivitykeeps = se attivi questo, la pausa ferma schermo e audio ma non l'attività sul desktop.

linux.copy.screenaudiodesktopactivity = lo schermo, l'audio e l'attività sul desktop

linux.copy.screenintakeiswaiting = la ricezione dei contenuti dello schermo è in attesa

linux.copy.screenshotslookback76 = gli ultimi 30 giorni

linux.copy.screenshotslookback77 = gli ultimi 6 mesi

linux.copy.screenshotslookback78 = l'ultimo anno

linux.copy.screenshotslookback79 = tutto quanto

linux.copy.screenshotslookback80 = niente da prima di oggi

linux.copy.seconds = secondi

linux.copy.segmentinterval = intervallo del segmento

linux.copy.settings = impostazioni

linux.copy.settingsactivityonlyhelp = solo l'attività sul desktop, con lo schermo e il suono disattivati.

linux.copy.settingssaved = impostazioni salvate.

linux.copy.solstoneappcantread = l'app di solstone non può leggere questo vault. controlla che la sua cartella ci sia e che l'unità su cui si trova sia connessa. niente cambia nel tuo diario mentre non è raggiungibile.

linux.copy.solstoneappcouldntsave = l'app di solstone non ha potuto salvare il punto a cui era arrivata nel vault. controlla lo spazio libero su questo computer.

linux.copy.solstoneappdidntfind = l'app di solstone non ha trovato un vault su questo computer. scegli invece la sua cartella.

linux.copy.solstoneapptakesnotesone = l'app di solstone prende le note di un vault su questo computer. tutte vanno nel tuo diario, poi ognuna quando cambia. il tuo vault resta com'è.

linux.copy.somenotescouldntgo = alcune note non sono arrivate nel tuo diario. l'app di solstone riproverà al prossimo avvio.

linux.copy.somethingansweredinsteadjournal = qualcosa ha risposto al posto del tuo diario

linux.copy.somethingansweredthiscomputerat = qualcosa ha risposto a questo computer a { $address }, e non è il diario con cui questo computer è abbinato. potrebbe essere un altro dispositivo che ora usa quell'indirizzo, o il tuo diario, se la sua identità è stata reimpostata. se la marca sotto "che cosa ha risposto" corrisponde a quella che il tuo diario mostra ora, abbina di nuovo questo computer.

linux.copy.somethingansweredthiscomputerthrough = qualcosa ha risposto tramite il relay. non è il diario abbinato con questo computer. con una connessione diretta sarebbe più chiaro.

linux.copy.starting = avvio in corso…

linux.copy.startpaused = avvia in pausa

linux.copy.startthesolstoneapp = avvia l'app di solstone

linux.copy.statusunavailable = stato non disponibile

linux.copy.syncingjournal = sincronizzazione con il tuo diario in corso…

linux.copy.takestmuxsessionsallit = prende le tue sessioni { $literal1 }, e tutto va nel tuo diario. richiede { $literal1 } su questo computer, e funziona tramite { $literal2 } e senza desktop.

linux.copy.terminal = terminale

linux.copy.thatdoesntmatch = non corrisponde

linux.copy.thatfolderisntobsidian = quella cartella non è un vault { $literal1 }, quindi l'app di solstone non l'ha aggiunta. scegli la cartella propria del vault.

linux.copy.thatfoldersnamecan = il nome di quella cartella non può essere il nome di un vault nel tuo diario. rinomina la cartella e riprova.

linux.copy.thatpairinglinkisntonethesolstoneappcanrea = l'app di solstone non riesce a leggere quel link di abbinamento. prendine uno nuovo dal tuo diario e riprova.

linux.copy.thefolderisntonthiscomputer = la cartella { $folder } non è più su questo computer.

linux.copy.thelogpreviewwaslimitedmorelogtextmaybeava = { $ws1 }[l'anteprima del registro è stata limitata; altro testo del registro potrebbe essere disponibile]{ $ws1 }

linux.copy.thepairingchangedwhileyouwerecheckingitsmark = l'abbinamento è cambiato mentre controllavi la sua marca. controlla la marca attuale prima di confermare.

linux.copy.thepairingwindowclosedgetanewpairinglinkfro = la finestra di abbinamento si è chiusa. ottieni un nuovo link di abbinamento dal tuo diario, poi riprova.

linux.copy.thesetakeeffectthenexttimethesolstoneappsta = le modifiche a "solo attività" hanno effetto al prossimo avvio dell'app di solstone.

linux.copy.thesolstoneappcannowconnecttoyourjournal = l'app di solstone ora può connettersi al tuo diario.

linux.copy.thesolstoneapphasntansweredyetcheckforades = l'app di solstone non ha ancora risposto. controlla se c'è una richiesta di condivisione del desktop, poi controlla lo stato.

linux.copy.thesolstoneapprestartedwithyoursavedsettings = l'app di solstone si è riavviata con le tue impostazioni salvate.

linux.copy.thewindowcouldntstartopenxfordetails = non è stato possibile avviare la finestra. apri { $path } per i dettagli.

linux.copy.thewindowcouldntstarttryopeningitagain = non è stato possibile avviare la finestra. prova ad aprirla di nuovo.

linux.copy.thewindowneedsgtk46ornewercouldntloadits = la finestra richiede { $literal1 } 4.6 o più recente. non è stato possibile caricare le sue librerie del desktop. apri { $path } per i dettagli.

linux.copy.thisisjournal = questo è il tuo diario

linux.copy.thismovessolstonetmuxinto = questa app integra solstone per { $literal1 }, che si ferma definitivamente. il materiale in attesa va nel tuo diario tramite questa app. ciò che non passa resta su questo computer. se questa app non è abbinata, si abbina al diario usato da solstone per { $literal1 }.

linux.copy.thisstartsthesolstoneappnowandatsigninopen = questo avvia l'app di solstone ora e all'accesso. solo aprire questa finestra non avvia la ricezione.

linux.copy.toolargebring = troppo grande per l'importazione

linux.copy.tryagain = riprova

linux.copy.turningthisoffstopsbringing = se lo disattivi, le modifiche non vengono più prese. ciò che è già nel tuo diario resta lì. ciò che è in attesa resta su questo computer finché non lo riattivi.

linux.copy.turnoff = disattiva

linux.copy.unavailable = non disponibile

linux.copy.updateshow = con gli aggiornamenti automatici attivi, l'app si aggiorna insieme al tuo diario quando il programma di installazione di solstone ha configurato entrambi su questo computer. altrimenti, esegui di nuovo il programma di installazione di solstone con --upgrade.

linux.copy.updatesjournalversion = versione del diario

linux.copy.usethisvault = usa questo vault

linux.copy.vault = vault

linux.copy.vaultsthiscomputer = vault su questo computer

linux.copy.vaultwiththisnameis = un vault con questo nome è già nel tuo diario

linux.copy.versionvalue = versione dell'app: { $value }

linux.copy.viewdetails = vedi i dettagli

linux.copy.waitingforthesolstoneapptoanswerifyourdeskt = in attesa che l'app di solstone risponda. se il tuo desktop chiede che cosa condividere, fai la tua scelta lì.

linux.copy.waitingforyoutoconfirmyourjournalsmark = in attesa che tu confermi la marca del tuo diario

linux.copy.waitingjournalupdate = in attesa di un aggiornamento del diario

linux.copy.waitingreachjournal = in attesa di connettersi al tuo diario

linux.copy.waitingtosync = in attesa di sincronizzazione

linux.copy.waitingvalue = in attesa di sincronizzazione: { $value }

linux.copy.webaddressesturnsondesktopaccessibility = indirizzi web (attiva l'accessibilità del desktop)

linux.copy.whatanswered = che cosa ha risposto

linux.copy.windowtitles = titoli delle finestre

linux.copy.windowtitlesleftoutofdesktopactivity = titoli delle finestre lasciati fuori dall'attività sul desktop

linux.copy.yesthisismyjournal = sì, questo è il mio diario

linux.copy.your = tuo

linux.copy.yourcurrentpairingstaysinuseuntilyouconfirm = il tuo abbinamento attuale resta in uso finché non confermi questa marca.

linux.copy.yourjournalnotsetupyet = il tuo diario, non ancora configurato

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap = la marca del tuo diario è confermata, ma non è stato possibile riavviare l'app di solstone. riprova.

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap2 = la marca del tuo diario è confermata, ma l'app di solstone richiede attenzione. controlla i dettagli, poi riprova.

linux.copy.yourjournalsmarkunavailablerightnow = la marca del tuo diario, non disponibile in questo momento

linux.copy.yoursettingsaresavedbutthesolstoneappcouldn = le tue impostazioni sono salvate, ma non è stato possibile riavviare l'app di solstone. riprova.

linux.copy.yoursettingsaresavedrestartthesolstoneappto = le tue impostazioni sono salvate. riavvia l'app di solstone per usarle ora.

linux.copy.yoursettingschangedoutsidethiswindowreadthem = le impostazioni sono cambiate al di fuori di questa finestra. rileggile prima di salvare.

linux.copy.yousaidthismarkdoesntmatchtheoneyourjourna2 = hai detto che questa marca non corrisponde a quella che mostra il tuo diario. il tuo abbinamento attuale resta in uso. ottieni un nuovo link di abbinamento dal tuo diario, oppure manda un'email a { $literal1 } e ti aiutiamo.

linux.desktop.clipboardcommandexitedunsuccessfully = il comando degli appunti è terminato senza successo

linux.desktop.couldnotopenyourjournalwaitforthesolstoneap = non è stato possibile aprire il tuo diario. attendi che l'app di solstone si riconnetta, poi riprova.

linux.desktop.couldntcopyrunsolstonelinuxabouttoselectand = non è stato possibile copiare. esegui `{ $literal1 } about` per selezionare e copiare le tue versioni.

linux.desktop.couldntcopywithoutxinstallitorrunsolstonel = non è stato possibile copiare senza { $value1 }. installalo, oppure esegui `{ $literal1 } about` per selezionare e copiare le tue versioni.

linux.desktop.observercommandmustberoutedbytherunloopowne = il comando dell'osservatore va instradato dal componente che gestisce il run loop

linux.doctor.cantreachyourdesktopxlogoutandbackintore = non è stato possibile connettersi al tuo desktop ({ $value1 }); esci e rientra per ripristinarlo

linux.doctor.couldnotreachthesessionbustocheckthepaneli = non è stato possibile connettersi al bus di sessione per controllare l'icona del pannello

linux.doctor.couldnotreadloginsessionsx = non è stato possibile leggere le sessioni di login: { $error }

linux.doctor.couldnotstarttheprobex = non è stato possibile avviare la sonda: { $error }

linux.doctor.displaynotsetstartsolstonelinuxfromthex11gr = { $literal1 } non impostata; avvia { $literal2 } dalla sessione grafica { $literal3 }

linux.doctor.followingsessionxwayland = sessione seguita { $session } (wayland)

linux.doctor.followingsessionxx11onx = sessione seguita { $session } (x11 su { $display })

linux.doctor.gnomeneedsanextensionrunsolstonelinuxpanelic = { $literal1 } ha bisogno di un'estensione; esegui { $literal2 }

linux.doctor.gstreamerinitializationfailedxinstallgstreamer = non è stato possibile inizializzare { $literal1 }: { $error }; installa { $literal1 } 1.x

linux.doctor.label.desktopsession = sessione del desktop

linux.doctor.label.fail = fallito

linux.doctor.label.gstreamer = gstreamer

linux.doctor.label.na = n.a.

linux.doctor.label.ok = ok

linux.doctor.label.panelicon = icona del pannello

linux.doctor.label.portal = xdg-desktop-portal

linux.doctor.label.pulse = pipewire (pulse)

linux.doctor.label.sessiontype = tipo di sessione

linux.doctor.label.synchealth = stato della sincronizzazione

linux.doctor.label.systemduser = systemd --user

linux.doctor.label.warn = avviso

linux.doctor.label.x11capture = cattura x11

linux.doctor.nodesktopsessionofyoursonthis = non hai una sessione desktop su questo computer. schermo e audio ne hanno bisogno

linux.doctor.nodesktopsessionofyoursonthiscomputernothing = non hai una sessione desktop su questo computer. schermo e audio aspettano che tu acceda qui (le sessioni remote non contano)

linux.doctor.notapplicablenognomeshellonthesessionbus = non applicabile (nessuna { $literal1 } Shell sul bus di sessione)

linux.doctor.notapplicablenox11display = non applicabile (nessun display { $literal1 })

linux.doctor.notapplicablewaylandsession = non applicabile (sessione wayland)

linux.doctor.notregisterednotneededonx11usingximagesrc = non registrato; non necessario su { $literal1 } (si usa { $literal2 })

linux.doctor.okbrowserregistrationchromechromiumedgeandfir = ok{ $ws1 }registrazione del browser{ $ws2 }chrome, chromium, edge e firefox

linux.doctor.okfirefoxsnapallowedtostartthesolstoneapp = ok{ $ws1 }firefox (snap){ $ws2 }autorizzato ad avviare l'app di solstone

linux.doctor.okfirefoxsnapasksyouoncetoletitstarttheso = ok{ $ws1 }firefox (snap){ $ws2 }ti chiede una volta di lasciargli avviare l'app di solstone

linux.doctor.orgfreedesktopportaldesktopnotregisteredon = { $literal1 } non registrato sul bus di sessione. installa o avvia { $literal2 }

linux.doctor.orgfreedesktopportaldesktopregisteredonsession = { $literal1 } registrato sul bus di sessione

linux.doctor.pipewiresrcvp8encandwebmmuxavailable = pipewiresrc, vp8enc e webmmux disponibili

linux.doctor.probepanickedinspectservicelogsandretry = il controllo è andato in panic. consulta i registri del servizio e riprova

linux.doctor.pulseaudiocompatibleserverreachable = server compatibile con { $literal1 } raggiungibile

linux.doctor.pulseaudiocompatibleserverunreachablexstartpip = server compatibile con { $literal1 } non raggiungibile: { $error }; avvia { $literal2 } Pulse o { $literal1 }

linux.doctor.screenaudioanddesktopactivityareoff = schermo, audio e attività sul desktop sono disattivati

linux.doctor.sessionbusprobefailedxstartagraphicalsession = il controllo del bus di sessione non è riuscito: { $error }. avvia una sessione grafica e assicurati che { $literal1 } sia installato

linux.doctor.sessionbusunreachablexstartagraphicalsession = bus di sessione non raggiungibile: { $error }; avvia una sessione grafica e assicurati che { $literal1 } sia installato

linux.doctor.systemctlusernotreachableruninsideasystemdus = { $literal1 } non raggiungibile; esegui dentro una sessione utente di systemd

linux.doctor.systemctlusernotreachablexruninsideasystemd = { $literal1 } non raggiungibile: { $error }; esegui dentro una sessione utente di systemd

linux.doctor.thegnomeextensionisinstalledbutoffrunsolston = l'estensione di { $literal1 } è installata ma disattivata; esegui { $literal2 }

linux.doctor.thegnomeextensionisonbutnopaneliconyetlog = l'estensione di { $literal1 } è attiva, ma l'icona del pannello non compare ancora. se non compare, termina la sessione e accedi di nuovo

linux.doctor.thepaneliconextensionisinstalledlogoutandba = l'estensione dell'icona del pannello è installata. termina la sessione e accedi di nuovo per completare la configurazione

linux.doctor.thisdesktopcanshowthepanelicon = questo desktop può mostrare l'icona del pannello

linux.doctor.timedoutafter2schecktheuserdbussessionand = tempo scaduto dopo 2 s. controlla la sessione D-Bus dell'utente e { $literal1 }

linux.doctor.unrecognizedsessiontypexwaylandorx11required = tipo di sessione non riconosciuto '{ $value }'; { $literal1 } o { $literal2 } richiesti

linux.doctor.warnbrowserregistrationmissingoroutofdatefor = avviso{ $ws1 }registrazione del browser{ $ws2 }le registrazioni per { $value1 } mancano o non sono aggiornate. avvia l'app di solstone per riscriverle

linux.doctor.warnchromiumsnapcantreachthesolstoneappasn = avviso{ $ws1 }chromium (snap){ $ws2 }non è stato possibile connettersi all'app di solstone; uno snap di chromium non ha modo di avviarla. usa chrome, edge o firefox

linux.doctor.warnfirefoxsnapasksyouoncetoletitstartthe = avviso{ $ws1 }firefox (snap){ $ws2 }ti chiede una volta il permesso di avviare l'app di solstone. doctor non è riuscito a leggere la tua risposta

linux.doctor.warnxcantreachthesolstoneappfrominsideafl = avviso{ $ws1 }{ $id }{ $ws1 }non è stato possibile connettersi all'app di solstone da dentro un flatpak; usa chrome, edge o firefox installati fuori da flatpak

linux.doctor.wayland = wayland

linux.doctor.x11randrandximagesrcavailable = { $literal1 } RandR e { $literal2 } disponibili

linux.doctor.x11randrunavailablexcheckdisplayandxserverr = { $literal1 } RandR non disponibile: { $error }; controlla { $literal2 } e il supporto RandR del server X

linux.doctor.x11usingximagesrccapture = x11 (cattura con { $literal1 })

linux.doctor.xcheckthatsystemdlogindisrunning = { $value1 }; controlla che { $literal1 } sia in esecuzione

linux.doctor.xdgsessiontypenotsetwaylandor = { $literal1 } non impostata; { $literal2 } o { $literal3 } richiesti

linux.doctor.ximagesrcmissinginstallthegstreamergoodplugins = { $literal1 } mancante; installa il pacchetto dei plugin good di { $literal2 }

linux.doctor.yourdesktopsessionisnttheoneinfrontofthes = la tua sessione desktop non è quella attiva sullo schermo. schermo e audio aspettano che lo diventi

linux.health.idleconfirmingwithyourjournal = inattivo, conferma in corso con il tuo diario

linux.health.idleconnected = inattivo, connesso

linux.health.idleconnecting = inattivo, connessione in corso

linux.health.idleconnectionunavailableheldonthisdevice = inattivo, connessione non disponibile (trattenuto su questo dispositivo)

linux.health.idleconnectionunavailableheldonthisdevice2 = inattivo, connessione non disponibile, trattenuto su questo dispositivo

linux.health.idlenostatus = inattivo, nessuno stato

linux.health.idleofflineheldonthisdevice = inattivo, non in linea (trattenuto su questo dispositivo)

linux.health.idleofflineheldonthisdevice2 = inattivo, non in linea, trattenuto su questo dispositivo

linux.health.idlepairagain = inattivo, abbina di nuovo

linux.health.idlepairingnotsaved = inattivo, abbinamento non salvato

linux.health.idlepairingrequired = inattivo, abbinamento richiesto

linux.health.idlepairingunsafe = inattivo, abbinamento non sicuro

linux.health.idlesyncing = inattivo, sincronizzazione in corso

linux.health.idlesyncuptodate = inattivo, sincronizzazione aggiornata

linux.health.idleupdaterequired = inattivo, aggiornamento richiesto

linux.health.journalmark = il tuo diario:{ $ws1 }{ $paired }

linux.health.markclaim = { $spoken }{ $ws1 }({ $claim })

linux.health.markclaimed = dichiarato, non verificato

linux.health.n0pending = 0 in attesa

linux.health.noidentitypresented = nessuna identità presentata

linux.health.onconfirmingwithyourjournal = attivo, conferma in corso con il tuo diario

linux.health.onconnected = attivo, connesso

linux.health.onconnecting = attivo, connessione in corso

linux.health.onconnectionunavailableheldonthisdevice = attivo, connessione non disponibile (trattenuto su questo dispositivo)

linux.health.onconnectionunavailableheldonthisdevice2 = attivo, connessione non disponibile, trattenuto su questo dispositivo

linux.health.onnostatus = attivo, nessuno stato

linux.health.onofflineheldonthisdevice = attivo, non in linea (trattenuto su questo dispositivo)

linux.health.onofflineheldonthisdevice2 = attivo, non in linea, trattenuto su questo dispositivo

linux.health.onpairagain = attivo, abbina di nuovo

linux.health.onpairingnotsaved = attivo, abbinamento non salvato

linux.health.onpairingrequired = attivo, abbinamento richiesto

linux.health.onpairingunsafe = attivo, abbinamento non sicuro

linux.health.onsyncing = attivo, sincronizzazione in corso

linux.health.onsyncuptodate = attivo, sincronizzazione aggiornata

linux.health.onupdaterequired = attivo, aggiornamento richiesto

linux.health.pendingunconfirmed = in attesa, non confermato

linux.health.sighting = { $header }:{ $ws1 }cosa ha risposto:{ $ws2 }{ $answer }{ $ws3 }{ $paired }{ $footer }

linux.health.syncconfirmingwithyourjournal = sincronizzazione: conferma in corso con il tuo diario

linux.health.syncconnecteduptodate = sincronizzazione: connesso; aggiornato

linux.health.syncconnecting = sincronizzazione: connessione in corso

linux.health.syncconnectingwaitwhilethisdeviceconnectstoy = sincronizzazione: connessione in corso. attendi che il dispositivo si connetta al tuo diario

linux.health.syncconnectionunavailableheldonthisdevice = sincronizzazione: connessione non disponibile; trattenuto su questo dispositivo

linux.health.syncconnectionunavailableheldonthisdevicerest = sincronizzazione: connessione non disponibile; trattenuto su questo dispositivo; riavvia l'app di solstone; se continua, abbina di nuovo questo dispositivo

linux.health.syncconnectionunavailablerestartthesolstoneapp = sincronizzazione: connessione non disponibile; riavvia l'app di solstone; se continua, abbina di nuovo questo dispositivo

linux.health.synchealthconnectingwaitwhilethisdeviceconnec = stato della sincronizzazione: connessione in corso. attendi che il dispositivo si connetta al tuo diario

linux.health.synchealthconnectionunavailablerestartthesolst = stato della sincronizzazione: connessione non disponibile; riavvia l'app di solstone; se continua, abbina di nuovo questo dispositivo

linux.health.synchealthofflineheldonthisdevicewillretry = stato della sincronizzazione: non in linea; trattenuto su questo dispositivo; riproverà

linux.health.synchealthpairingnotsavedfixthisdevicespair = stato della sincronizzazione: abbinamento non salvato; sistema i permessi di abbinamento di questo dispositivo, poi riavvia l'app di solstone

linux.health.synchealthpairingunsaferepairthisdevicespair = stato della sincronizzazione: abbinamento non sicuro; ripara l'abbinamento di questo dispositivo e riavvia l'app di solstone

linux.health.synchealthpairthisdevicewithyourjournal = stato della sincronizzazione: abbina questo dispositivo con il tuo diario

linux.health.synchealthpairthisdevicewithyourjournalagain = stato della sincronizzazione: abbina di nuovo questo dispositivo con il tuo diario

linux.health.synchealthupdaterequiredupdatethesolstoneapp = stato della sincronizzazione: aggiornamento richiesto; aggiorna l'app di solstone

linux.health.synchealthwaitwhilethisdeviceconfirmswithyou = stato della sincronizzazione: attendi che il dispositivo completi la conferma con il tuo diario

linux.health.synchealthyourjournalisreceivingnotconfirmed = stato della sincronizzazione: sincronizzazione in corso. il tuo diario non ha ancora dato conferma

linux.health.syncingfallback = sincronizzazione in corso...

linux.health.syncnostatus = sincronizzazione: nessuno stato

linux.health.syncnostatusfromthesolstoneapprightnow = sincronizzazione: nessuno stato dall'app di solstone in questo momento

linux.health.syncnostatusthesolstoneappisnotrunningorha = sincronizzazione: nessuno stato; l'app di solstone non è in esecuzione, o non ha ancora uno stato

linux.health.syncofflineheldonthisdevicewillretry = sincronizzazione: non in linea; trattenuto su questo dispositivo; riproverà

linux.health.syncofflinewillretry = sincronizzazione: non in linea; riproverà

linux.health.syncpairagain = sincronizzazione: abbina di nuovo

linux.health.syncpairagainpairthisdevicewithyourjournala = sincronizzazione: abbina di nuovo; abbina di nuovo questo dispositivo con il tuo diario

linux.health.syncpairingnotsaved = sincronizzazione: abbinamento non salvato

linux.health.syncpairingnotsavedfixthisdevicespairingper = sincronizzazione: abbinamento non salvato; sistema i permessi di abbinamento di questo dispositivo, poi riavvia l'app di solstone

linux.health.syncpairingrequired = sincronizzazione: abbinamento richiesto

linux.health.syncpairingrequiredpairthisdevicewithyourjou = sincronizzazione: abbinamento richiesto; abbina questo dispositivo con il tuo diario

linux.health.syncpairingunsafe = sincronizzazione: abbinamento non sicuro

linux.health.syncpairingunsaferepairthisdevicespairingand = sincronizzazione: abbinamento non sicuro; ripara l'abbinamento di questo dispositivo e riavvia l'app di solstone

linux.health.syncpairthisdevicewithyourjournal = sincronizzazione: abbina questo dispositivo con il tuo diario

linux.health.syncpairthisdevicewithyourjournalagain = sincronizzazione: abbina di nuovo questo dispositivo con il tuo diario

linux.health.syncprogress = sincronizzazione: { $progress }

linux.health.syncsyncingyourjournalisreceivingnotconfirmed = sincronizzazione in corso. il tuo diario non ha ancora dato conferma

linux.health.syncupdaterequiredupdatethesolstoneapp = sincronizzazione: aggiornamento richiesto; aggiorna l'app di solstone

linux.health.syncupdatethesolstoneapp = sincronizzazione: aggiorna l'app di solstone

linux.health.syncuptodate = sincronizzazione: aggiornato

linux.health.syncwaitwhilethisdeviceconfirmswithyourjourn = sincronizzazione: attendi che il dispositivo completi la conferma con il tuo diario

linux.health.syncwaitwhilethisdeviceconnectstoyourjournal = sincronizzazione: attendi che il dispositivo si connetta al tuo diario

linux.health.thesolstoneappisnotrunningorhasnostatusyet = l'app di solstone non è in esecuzione, o non ha ancora uno stato

linux.health.unknownjournalseenatx = rilevato un diario sconosciuto all'indirizzo { $address }

linux.health.unknownjournalseenthroughtherelay = diario sconosciuto rilevato tramite il relay

linux.health.uptodateat = stato della sincronizzazione: aggiornato ({ $timestamp })

linux.health.waitingforyoutoconfirmyourjournalsmarknothi = in attesa che tu confermi la marca del tuo diario. niente di ciò che è in attesa arriva nel tuo diario finché non lo fai.{ $ws1 }quando puoi, esegui: { $literal2 }

linux.import.allhistory = tutta la cronologia delle importazioni nel tuo diario

linux.import.attention = richiede attenzione

linux.import.cannotconvert = questo dispositivo non può convertire questa foto

linux.import.delivered = arrivato nel tuo diario

linux.import.expired = scaduta

linux.import.explanation = aggiunge qualsiasi file che scegli qui o rilasci su questa finestra. il tuo diario capisce che cos'è.

linux.import.explanationnodrop = aggiunge qualsiasi file che scegli qui. il tuo diario riconosce il tipo di file.

linux.import.filekind = il tuo diario non può accettare questo tipo di file

linux.import.filemissing = manca la copia su questo dispositivo

linux.import.filenotread = non è stato possibile leggerlo. aggiungilo di nuovo

linux.import.filetoolarge = supera le dimensioni accettate dal tuo diario

linux.import.held = per ora questi file non vanno nel tuo diario. il motivo è indicato accanto a ciascuno.

linux.import.inyourjournalrel = arrivato nel tuo diario · { $when }

linux.import.journalrefusal = il tuo diario non ha potuto accettarlo.

linux.import.moreimports = altre importazioni

linux.import.moreimportssub = guide, opzioni e cronologia delle importazioni nel tuo diario

linux.import.namedrefusal = { $name }: { $reason }

linux.import.noroom = non c'è abbastanza spazio su questo dispositivo

linux.import.nothingwassaved = non è stato salvato niente su questo dispositivo.

linux.import.nothingyet = ancora niente.

linux.import.pairagain = il tuo diario ha smesso di accettare questo dispositivo. le importazioni restano in attesa qui finché non lo abbini di nuovo.

linux.import.readytoreview = pronto da rivedere

linux.import.recentrow.a11y = { $name }, arrivato nel tuo diario, { $when }. apri nel tuo diario.

linux.import.remove.a11y = rimuovi { $name }

linux.import.removeerror = non è stato possibile rimuoverlo. riprova.

linux.import.removereadytoreview = questo rimuove la copia su questo dispositivo. la copia in attesa nel tuo diario resta lì finché non la scarti o non scade.

linux.import.reviewdetail = salvato nel tuo diario. mostra l'anteprima e conferma per iniziare.

linux.import.reviewdetailhour = salvato nel tuo diario. rivedi entro un'ora prima che il tuo diario rimuova la copia in attesa.

linux.import.reviewexpireddetail = la copia in attesa nel tuo diario è scaduta. questo dispositivo tiene ancora il file.

linux.import.reviewinjournal = rivedi nel tuo diario

linux.import.reviewinjournal.a11y = rivedi { $name } nel tuo diario

linux.import.saved = salvato su questo dispositivo: { $count }

linux.import.saving = salvataggio in corso su questo dispositivo: { $saved } di { $total }

linux.import.sendagain = invia di nuovo per rivedere

linux.import.sendagain.a11y = invia di nuovo { $name } per rivederlo

linux.import.sending = invio in corso

linux.import.sendingellipsis = invio al tuo diario in corso…

linux.import.sendingtojournal = invio al tuo diario in corso.

linux.import.statusneedsyou = le importazioni richiedono la tua attenzione

linux.import.statusneedsyousub = apri l'importazione per vedere perché.

linux.import.statusreadytoreview = { $count ->
    [one] { $display } importazione pronta da rivedere
    [many] { $display } di importazioni pronte da rivedere
   *[other] { $display } importazioni pronte da rivedere
    }

linux.import.statusreadytoreviewsub = apri l'importazione per rivedere e iniziare.

linux.import.statusrow.a11y = importazione, { $detail }.

linux.import.steperror = non è stato possibile completare questo passaggio. riprova.

linux.import.storeerror = non è stato possibile leggere le importazioni su questo computer. non è stato rimosso niente.

linux.import.tile.a11y = importazione, { $state }. { $detail }.

linux.import.trynow.a11y = prova { $name } ora

linux.import.waitforjournal = le importazioni restano in attesa su questo dispositivo finché non connetti un diario.

linux.import.waitformark = le importazioni restano in attesa finché non confermi la marca del tuo diario.

linux.import.waitforupdate = le importazioni restano in attesa finché il tuo diario non è aggiornato.

linux.import.waiting = in attesa

linux.import.waitingdetail = in attesa di invio al tuo diario

linux.import.waitingforjournal = in attesa di invio al tuo diario.

linux.import.waitingforjournalshort = in attesa del tuo diario

linux.import.waitingforyourreview = in attesa della tua revisione

linux.import.waitingreconnect = in attesa che il tuo diario si riconnetta.

linux.journalmark.journal = diario: { $value1 }·{ $value2 }

linux.journalmark.journaljournal = diario: il tuo diario

linux.journalmark.journalnotpaired = diario: non abbinato

linux.journalmark.journalsmarkunavailableright = marca del tuo diario: non disponibile ora

linux.journalmark.markwordsyougavedon = le parole della marca che hai indicato non corrispondono alla marca del diario, quindi questo computer non è abbinato. controlla le parole, prendi un nuovo link di abbinamento dal tuo diario e abbina di nuovo.

linux.journalmark.markwordsyougavedon2 = le parole della marca che hai dato non corrispondono alla marca del diario.

linux.journalmark.notchangedcurrentpairingstays = non è cambiato. l'abbinamento attuale resta in uso. niente di ciò che questo computer ha conservato è andato a quel diario tramite questo link.

linux.journalmark.notpairedgetfreshpairing = non abbinato. prendi un nuovo link di abbinamento dal tuo diario e abbina questo computer.

linux.journalmark.pairingcancelledcurrentpairingstays = abbinamento annullato. l'abbinamento attuale resta in uso.

linux.journalmark.pairingcancelledgetfreshpairing = abbinamento annullato. prendi un nuovo link di abbinamento dal tuo diario e abbina di nuovo quando vuoi.

linux.journalmark.pastepairinglinkfromjournal = incolla il link di abbinamento dal tuo diario, poi premi invio:{ $ws1 }

linux.journalmark.setupfailedpairinglinkwas = configurazione iniziale non riuscita: il link di abbinamento non era valido.

linux.journalmark.yousaidthismarkdoesn = hai detto che questa marca non corrisponde a quella che mostra il tuo diario, quindi questo computer non è abbinato. potresti aver incollato il link sbagliato, o qualcosa non va. prendi un nuovo link di abbinamento dal tuo diario e abbina di nuovo, oppure scrivi a { $literal1 } e ti aiuteremo.

linux.metadata.autostartcomment = l'app di solstone prende ciò che condividi con lei, e tutto va nel tuo diario

linux.metadata.autostartname = app di solstone

linux.metadata.gnomedescription = strumento ausiliario di { $command } per l'attività sul desktop

linux.metadata.gnomename = ausiliario di attività di solstone

linux.metadata.kwindescription = Ausiliario di attività di KWin per { $command }

linux.metadata.kwinname = ausiliario di attività di solstone

linux.metadata.name = solstone

linux.metadata.packagedescription = l'app di solstone per linux. prende lo schermo e l'audio che condividi con lei, e tutto va nel tuo diario.

linux.metadata.packagesummary = l'app di solstone per linux: ciò che condividi va nel tuo diario

linux.metadata.service = app di solstone per linux

linux.notification.copied = copiato

linux.notification.screenelementsmissing = la ricezione dei contenuti dello schermo non può iniziare: { $literal1 } non ha { $elements }. installa i plugin { $literal2 }, good e base di { $literal1 } con il tuo gestore di pacchetti, poi scegli riprova nella pagina dello schermo.

linux.notification.screenelementsmissingx11 = la ricezione dei contenuti dello schermo non può iniziare: { $literal1 } non ha { $elements }. installa i plugin good e base di { $literal1 } con il tuo gestore di pacchetti, poi scegli riprova nella pagina dello schermo.

linux.pair.cancel = annulla

linux.pair.continue = continua

linux.pair.onemorestepcheckyourjournalsmarkyourjournal = ancora un passaggio: controlla la marca del tuo diario.{ $ws1 }{ $ws2 }marca del tuo diario: { $spoken }{ $ws1 }{ $ws1 }il tuo diario mostra la stessa marca nella vista rete. dovrebbe essere identica.{ $ws1 }corrisponde al tuo diario? digita { $literal3 } o { $literal4 }:{ $ws1 }

linux.pair.onemorestepcheckyourjournalsmarkyourjournal2 = ancora un passaggio: controlla la marca del tuo diario.{ $ws1 }{ $ws2 }marca del tuo diario: non disponibile ora{ $ws1 }{ $ws1 }non è stato possibile verificare.{ $ws1 }questo computer non ha potuto determinare la marca del tuo diario, quindi non c'è niente da confrontare. { $literal3 } solo se hai la certezza che il link provenga dal tuo diario.{ $ws1 }digita { $literal3 } per abbinare comunque, o { $literal4 } per fermarti:{ $ws1 }

linux.pair.pairingcancellednothingthiscomputerhaskeptwen = abbinamento annullato. niente di ciò che questo computer ha conservato è andato a quel diario tramite questo link. prendi un nuovo link di abbinamento dal tuo diario e ripeti la configurazione iniziale quando vuoi.

linux.pair.themarkwordsyougavedontmatchthejournalsma = le parole della marca che hai dato non corrispondono alla marca del diario, quindi questo computer non è abbinato, e niente di ciò che ha conservato è andato a quel diario tramite questo link. controlla le parole, ottieni un nuovo link di abbinamento dal tuo diario ed esegui di nuovo la configurazione iniziale.

linux.pair.thiscomputercouldntworkoutthejournalsmarks = questo computer non ha potuto determinare la marca del diario, quindi le parole che hai dato non si possono confrontare. questo computer non è abbinato, e niente di ciò che ha conservato è andato a quel diario tramite questo link. ottieni un nuovo link di abbinamento dal tuo diario ed esegui la configurazione iniziale in un terminale per decidere da te.

linux.pair.thiscomputercouldntworkoutthejournalsmarks2 = questo computer non ha potuto determinare la marca del diario, quindi le parole che hai dato non si possono confrontare. in attesa che tu confermi la marca del tuo diario. niente di ciò che è in attesa va nel tuo diario finché non lo fai. esegui { $literal1 } in un terminale per decidere da te.

linux.pair.whenyourereadyrunsolstonelinuxconfirm = quando vuoi, esegui: { $literal1 }

linux.pair.yousaidthismarkdoesntmatchtheoneyourjourna = hai detto che questa marca non corrisponde a quella che mostra il tuo diario, quindi questo computer non è abbinato, e niente di ciò che ha conservato è andato a quel diario tramite questo link. potresti aver incollato il link sbagliato, o qualcosa non va. prendi un nuovo link di abbinamento dal tuo diario ed esegui di nuovo la configurazione iniziale, oppure scrivi a { $literal1 } e ti aiuteremo.

linux.panel.couldnotreachthedesktoptocheckwhatitneeds = non è stato possibile connettersi al desktop per controllare che cosa gli serve

linux.panel.couldnotreachthesolstoneappx = non è stato possibile connettersi all'app di solstone: { $reason }

linux.panel.couldnotreachthisdesktoptofindoutwhatitnee = non è stato possibile connettersi a questo desktop per scoprire che cosa gli serve.

linux.panel.donethepaneliconisinyourpanelnow = fatto. l'icona è ora nel pannello.

linux.panel.dontaskagain = non chiedere di nuovo

linux.panel.erroractivityhelperassetsdirectorynotfound = errore: directory delle risorse dell'ausiliario di attività non trovata

linux.panel.errorfailedtocopygnomeactivityhelperx = errore: non è stato possibile copiare l'ausiliario di attività { $literal1 }: { $err }

linux.panel.errorfailedtocopykwinactivityhelperx = errore: non è stato possibile copiare l'ausiliario di attività { $literal1 }: { $err }

linux.panel.errornoactivityhelperassetsfoundinx = errore: nessuna risorsa dell'ausiliario di attività trovata in { $source }

linux.panel.gnomegaveananswerwedonotknowx = { $literal1 } ha dato una risposta che non conosciamo: { $other }

linux.panel.gnomeinstalledtheextensionbutcouldnotturnit = { $literal1 } ha installato l'estensione ma non ha potuto attivarla

linux.panel.gnomeissetnottoloadextensionssothepanelico = { $literal1 } è impostato per non caricare le estensioni, quindi l'icona del pannello non può tornare in questo modo

linux.panel.gnomeneedsoneextensionbeforethepaneliconcan = { $literal1 } richiede un'estensione per mostrare l'icona del pannello. da quell'icona puoi mettere in pausa e riprendere.

linux.panel.gnometooktheextensionbutthepaneliconhasnot = { $literal1 } ha accettato l'estensione, ma l'icona del pannello non è apparsa. esegui { $literal2 } doctor per controllare lo stato.

linux.panel.gnometooktheextensionbutthepaneliconhasnot2 = { $literal1 } ha accettato l'estensione, ma l'icona del pannello non è ancora apparsa. aspetta un momento, poi esegui: { $literal2 } doctor

linux.panel.gnomewillaskyoutoconfirmacceptittoaddthep = { $literal1 } ti chiederà conferma. conferma per aggiungere l'estensione dell'icona del pannello.

linux.panel.gnomewouldnotturntheextensionon = { $literal1 } non ha voluto attivare l'estensione

linux.panel.installedactivityhelperassetstouserdatadirect = installate le risorse dell'ausiliario di attività nelle directory dei dati utente.

linux.panel.logoutandbackinthenrunthisagain = esci e rientra, poi esegui di nuovo questo comando.

linux.panel.nochangeyoucanrunthisagainanytime = nessuna modifica. puoi eseguire di nuovo questo comando in qualsiasi momento.

linux.panel.noinstalledappindicatorextensiontoturnon = nessuna estensione appindicator installata da attivare

linux.panel.noteyoumustexplicitlyenabletheextensionorscr = nota: devi attivare esplicitamente l'estensione o lo script nella tua sessione desktop.

linux.panel.nothingherecansetupapanelicononthisdesktop = qui non c'è un modo per configurare un'icona del pannello su questo desktop.

linux.panel.nothingtodo = niente da fare.

linux.panel.nothingtosetuphere = niente da configurare qui.

linux.panel.notnow = non ora

linux.panel.notrunning = l'app di solstone non è in esecuzione, quindi non c'è niente da mettere in pausa o riprendere.

linux.panel.pausedrunsolstonelinuxresumewhenyouwantitba = in pausa. esegui { $literal1 } resume quando vuoi riprendere.

linux.panel.setitup = configurala

linux.panel.solstoneapp = app di solstone

linux.panel.thedownloadedextensioncouldnotbeunpacked = non è stato possibile estrarre l'estensione scaricata

linux.panel.theextensioncouldnotbedownloadedcheckthenetw = non è stato possibile scaricare l'estensione; controlla la connessione di rete

linux.panel.thegnomeextensionisalreadyonifthepanelicon = l'estensione di { $literal1 } è già attiva. se l'icona del pannello manca ancora, termina la sessione e accedi di nuovo.

linux.panel.thegnomeextensionisinstalledbutturnedoffturn = l'estensione di { $literal1 } è installata ma disattivata. attivazione in corso.

linux.panel.thepaneliconextensionisinstalledbutgnomehas = l'estensione dell'icona del pannello è installata, ma { $literal1 } non l'ha ancora rilevata.

linux.panel.thepaneliconextensionisinstalledlogoutandba = l'estensione dell'icona del pannello è installata. esci e rientra, poi esegui di nuovo { $literal1 }.

linux.panel.thepaneliconisalreadyavailableonthisdesktop = l'icona del pannello è già disponibile su questo desktop.

linux.panel.thepaneliconisnotsetupx = l'icona del pannello non è configurata: { $reason }

linux.panel.thepaneliconisreadypauseandresumeareinthe = l'icona del pannello è pronta. ora puoi mettere in pausa e riprendere dal pannello.

linux.panel.thesolstoneappisnotrunningsothereisnothing = l'app di solstone non è in esecuzione, quindi non c'è niente da mettere in pausa o riprendere.

linux.panel.thisdesktopdoesnotallowextensionstobeinstall = questo desktop non consente di installare le estensioni

linux.panelicon.resumed = ricezione ripresa.

linux.screenshots.bringcount = { $count ->
    [one] importa 1 screenshot
    [many] importa { $formatted } di screenshot
   *[other] importa { $formatted } screenshot
}

linux.screenshots.refusedcount = { $count ->
    [one] non è stato possibile importare 1 screenshot, che resta nella cartella.
    [many] non è stato possibile importare { $formatted } di screenshot, che restano nella cartella.
   *[other] non è stato possibile importare { $formatted } screenshot, che restano nella cartella.
}

linux.screenshots.total = { $count ->
    [one] 1 screenshot
    [many] { $formatted } di screenshot
   *[other] { $formatted } screenshot
}

linux.screenshots.unreadablecount = { $count ->
    [one] non è stato possibile leggere 1 screenshot.
    [many] non è stato possibile leggere { $formatted } di screenshot.
   *[other] non è stato possibile leggere { $formatted } screenshot.
}

linux.service.currentexecutablehasnoparentdirectory = l'eseguibile attuale non ha una cartella superiore

linux.service.errorremovingxx = Errore nella rimozione di { $value1 }: { $error }

linux.service.errorwritingservicefilesx = Errore nella scrittura dei file di servizio: { $error }

linux.service.homeisnotsetcannotlocateuserservicefiles = HOME non è impostata; non è stato possibile trovare i file di servizio utente

linux.service.invalidservicepid = PID del servizio non valido

linux.service.removed = Rimosso: { $value1 }

linux.service.servicepidunavailable = PID del servizio non disponibile

linux.service.servicerestartfailedx = Riavvio del servizio non riuscito: { $error }

linux.service.systemctlcouldnotrestartsolstonelinuxservicex = systemctl non ha potuto riavviare { $literal1 }.service:{ $ws2 }{ $value1 }

linux.service.systemctlnotfound = systemctl non trovato

linux.service.systemctlstopfailed = systemctl stop non riuscito

linux.service.warningcouldnotremoveerror = Avviso: non è stato possibile rimuovere { $value1 }: { $error }

linux.service.warningcouldnotremoveeverybrowserregistration = Avviso: non è stato possibile rimuovere tutte le registrazioni del browser: { $error }

linux.service.warningcouldnotwriteeverybrowserregistrationx = Avviso: non è stato possibile scrivere tutte le registrazioni del browser: { $error }

linux.service.warningsystemctlenablenowfailedrunsystemctlus = Avviso: systemctl enable --now non riuscito; esegui '{ $literal1 }' per esaminare l'errore

linux.service.warningsystemctlenablenowfailedxrunsystemctl = Avviso: systemctl enable --now non riuscito: { $error }; esegui '{ $literal1 }' dopo che systemd è disponibile

linux.service.warningsystemctlstartfailedrunsystemctluserst = Avviso: systemctl start non riuscito; esegui '{ $literal1 }' per esaminare l'errore

linux.service.warningsystemctlstartfailedxrunsystemctluser = Avviso: systemctl start non riuscito: { $error }; esegui '{ $literal1 }' dopo che systemd è disponibile

linux.service.warningsystemctlxfailedrunsystemctluserxtoi = Avviso: systemctl { $operation } non riuscito; esegui '{ $literal1 } { $operation }' per esaminare l'errore

linux.service.warningsystemctlxfailedxrunsystemctluserxaf = Avviso: systemctl { $operation } non riuscito: { $error }; esegui '{ $literal1 } { $operation }' dopo che systemd è disponibile

linux.service.wrotex = Scritto: { $value1 }

linux.shared.cli.versionlastknown = { $value1 } (ultimo noto)

linux.shared.copy.connected = connesso

linux.shared.copy.status = stato

linux.shared.copy.yourjournalshowsthissamemarkinitsnetworkapp = il tuo diario mostra la stessa marca nella vista rete. dovrebbe essere identica.

linux.shared.health.unknown = sconosciuto

linux.shared.pair.confirmcantaskyouaboutyourjournalsmarkhere = qui confirm non può chiederti la marca del tuo diario. eseguilo in un terminale oppure indica le due parole della marca con --mark "word word".

linux.shared.pair.couldntverify = non è stato possibile verificare.

linux.shared.pair.doesthismatchyourjournaltypeyesorno = corrisponde al tuo diario? digita { $literal1 } o { $literal2 }:{ $ws3 }

linux.shared.pair.givethetwowordsofyourjournalsmarklikemark = dai le due parole della marca del tuo diario, come { $literal1 }.

linux.shared.pair.notpaired = non abbinato.

linux.shared.pair.setupcantaskyouaboutyourjournalsmarkherer = qui setup non può chiederti la marca del tuo diario. eseguilo in un terminale oppure indica le due parole della marca con --mark "word word".

linux.shared.pair.thetwowordsofthemarkyourjournalsnetworkapp = le due parole della marca nella vista rete del tuo diario. servono quando non c'è un terminale in cui chiedertele.

linux.shared.pair.typecontinuetopairanywayorcanceltostop = digita { $literal1 } per abbinare comunque, o { $literal2 } per fermarti:{ $ws3 }

linux.shared.pair.waitingforyoutoconfirmyourjournalsmarknothi = in attesa che tu confermi la marca del tuo diario. niente di ciò che è in attesa va nel tuo diario finché non lo fai.

linux.shared.pair.yourjournalsmarkisalreadyconfirmednothingto = la marca del tuo diario è già confermata. niente da fare.

linux.shared.tray.offline = non in linea

linux.sharedsources.also = anche su

linux.sharedsources.cli = Obsidian: { $state }

linux.sharedsources.many = da { $count } altri dispositivi

linux.sharedsources.one = da un altro dispositivo

linux.sharedsources.pair = { $first } · { $second }

linux.shell.activitystillon = l'attività è ancora attiva.

linux.shell.afternoon = buon pomeriggio

linux.shell.amountsince = { $total }, dal giorno { $date }

linux.shell.attention = richiede attenzione

linux.shell.browserunavailable = per ora non parte la ricezione delle pagine del browser.

linux.shell.checking = controllo in corso…

linux.shell.evening = buonasera

linux.shell.hourcount = { $count ->
    [one] { $display } ora
    [many] { $display } ore
   *[other] { $display } ore
    }

linux.shell.hoursago = { $count ->
    [one] { $display } ora fa
    [many] { $display } ore fa
   *[other] { $display } ore fa
    }

linux.shell.intakeunreadable = non è stato possibile leggere il registro di quanto è stato preso.

linux.shell.itemcount = { $count ->
    [one] { $display } elemento
    [many] { $display } elementi
   *[other] { $display } elementi
    }

linux.shell.lessthanminute = meno di un minuto

linux.shell.lessthanminuteleft = in pausa, meno di un minuto rimasto

linux.shell.minutecount = { $count ->
    [one] { $display } minuto
    [many] { $display } minuti
   *[other] { $display } minuti
    }

linux.shell.minutesago = { $minutes } min fa

linux.shell.month.april = aprile

linux.shell.month.august = agosto

linux.shell.month.december = dicembre

linux.shell.month.february = febbraio

linux.shell.month.january = gennaio

linux.shell.month.july = luglio

linux.shell.month.june = giugno

linux.shell.month.march = marzo

linux.shell.month.may = maggio

linux.shell.month.november = novembre

linux.shell.month.october = ottobre

linux.shell.month.september = settembre

linux.shell.monthday = { $day } { $month }

linux.shell.monthdayyear = { $day } { $month } { $year }

linux.shell.morning = buongiorno

linux.shell.notecount = { $count ->
    [one] { $display } nota
    [many] { $display } note
   *[other] { $display } note
    }

linux.shell.pagecount = { $count ->
    [one] { $display } pagina
    [many] { $display } pagine
   *[other] { $display } pagine
    }

linux.shell.readytosetup = pronta da configurare

linux.shell.screenmissingplugin = manca un plugin di { $literal1 }.

linux.shell.screensharingnotallowed = condivisione dello schermo non consentita.

linux.shell.screenshotcount = { $count ->
    [one] { $display } screenshot
    [many] { $display } screenshot
   *[other] { $display } screenshot
    }

linux.shell.screenstartfailed = non è stato possibile avviare la ricezione dei contenuti dello schermo.

linux.shell.settingup = configurazione in corso

linux.shell.terminalunavailable = le sessioni del terminale non possono avviarsi in questo momento.

linux.shell.tileneedsattention = { $source } richiede attenzione

linux.shell.untilresume = in pausa finché non riprendi

linux.shell.withaudio = con audio

linux.shell.withaudioactivity = con audio e attività

linux.shell.yesterday = ieri

linux.state.stoppedbyanerrorrestarting = arresto per un errore, riavvio in corso

linux.state.terminalisoff = il terminale è disattivato

linux.state.tmuxnotfound = { $literal1 } non si trova

linux.state.waitingsolstonefortmuxisstillinstalled = in attesa: solstone per { $literal1 } è ancora installato. per trasferirlo, attiva il terminale nell'app o esegui `{ $literal2 } terminal on`

linux.status.browsernobrowserconnected = browser: nessun browser connesso

linux.status.browserthesolstoneappisnotrunning = browser: l'app di solstone non è in esecuzione

linux.status.pausedsononewpagesaretaken = { $ws1 }in pausa, quindi non vengono prese nuove pagine

linux.status.theroomforbrowserpagesonthis = { $ws1 }lo spazio per le pagine del browser su questo computer è pieno, quindi non vengono prese nuove pagine finché alcune non arrivano nel tuo diario

linux.sync.checkingjournal = controllo del diario in corso...

linux.sync.checkingx = controllo di { $day } in corso...

linux.sync.probefailednextinxs = { $count ->
    [one] controllo non riuscito, nuovo tentativo tra { $count } secondo
    [many] controllo non riuscito, nuovo tentativo tra { $count } secondi
   *[other] controllo non riuscito, nuovo tentativo tra { $count } secondi
}

linux.sync.probingjournal = controllo del diario in corso...

linux.sync.syncing = sincronizzazione in corso...

linux.sync.uploadingx = caricamento di { $segment-key } in corso

linux.sync.xsuntilprobe = { $count ->
    [one] { $count } secondo al prossimo controllo
    [many] { $count } secondi al prossimo controllo
   *[other] { $count } secondi al prossimo controllo
}

linux.synchealth.ifyourecentlyresetjournal = se hai reimpostato il tuo diario di recente, abbina di nuovo questo dispositivo.

linux.synchealth.thisislesscertainthan = questo riscontro è meno certo di quello di una connessione diretta.

linux.terminal.control.bringold = trasferimento di ciò che è in attesa

linux.terminal.control.confirmationsolstoneappisnt = { $confirmation } l'app di solstone non è in esecuzione; questo ha effetto quando si avvia.

linux.terminal.control.couldnotmovesolstonetmux = non è stato possibile trasferire solstone per { $literal1 }: { $error }

linux.terminal.control.couldnotreachsolstoneapp = non è stato possibile connettersi all'app di solstone: { $error }

linux.terminal.control.couldnotrecordmoveyet = non è stato ancora possibile registrare il trasferimento: { $error }

linux.terminal.control.couldnotsavethaterror = non è stato possibile salvare quello: { $error }

linux.terminal.control.ignoredsettingkey = { $ws1 }impostazione ignorata: { $key }

linux.terminal.control.isoff = il terminale è disattivato.

linux.terminal.control.ison = il terminale è attivo.

linux.terminal.control.morethanoneoldpairing = { $ws1 }più di un vecchio abbinamento: { $value1 }

linux.terminal.control.moving = trasferimento di solstone per tmux in corso.

linux.terminal.control.movingsolstonetmuxneedsok = per trasferire solstone per { $literal1 } serve il tuo ok. esegui il comando in un terminale oppure aggiungi --yes a `terminal adopt-{ $literal1 }`.

linux.terminal.control.movingsolstonetmuxphase = { $ws1 }trasferimento di solstone per { $literal2 } in corso: { $phase }

linux.terminal.control.newterminalhistoryfromhere = { $ws1 }nuova cronologia del terminale da qui, e ciò che è già nel tuo diario resta ({ $reason })

linux.terminal.control.nosolstonetmuxmove = non c'è solstone per { $literal1 } da trasferire.

linux.terminal.control.problem = { $ws1 }problema: { $value1 }

linux.terminal.control.recordmovingsolstonetmuxcan = il registro dello spostamento di solstone per { $literal1 } non si può leggere: { $value1 }. per favore contatta il supporto e non eliminarlo.

linux.terminal.control.screenaudiorestartappafter = schermo e audio: riavvia l'app dopo aver effettuato l'accesso al desktop su questo computer

linux.terminal.control.screenisoff = schermo, audio e attività sul desktop sono disattivati.

linux.terminal.control.screenison = schermo, audio e attività sul desktop sono attivi.

linux.terminal.control.screenoffstatus = schermo, audio e attività sul desktop: disattivati

linux.terminal.control.solstoneappdidnotanswer = l'app di solstone non ha risposto in tempo; riprova tra un momento

linux.terminal.control.solstoneappdidnotanswer2 = l'app di solstone non ha risposto, quindi non è cambiato niente; riprova tra un momento.

linux.terminal.control.solstoneappisstartingtry = l'app di solstone si sta avviando; riprova tra un momento.

linux.terminal.control.solstoneappisstillmoving = il trasferimento di solstone per { $literal1 } è ancora in corso. l'app di solstone lo completerà da sola.

linux.terminal.control.solstoneappneedsrestartingbefore = l'app di solstone deve essere riavviata prima di poter trasferire solstone per { $literal1 }.

linux.terminal.control.solstonetmuxhasalreadymoved = solstone per { $literal1 } è già stato trasferito.

linux.terminal.control.solstonetmuxhasmoved = solstone per { $literal1 } è stato trasferito.

linux.terminal.control.solstonetmuxhasmovedsolstone = solstone per { $literal1 } è stato trasferito. l'app di solstone completerà il resto all'avvio.

linux.terminal.control.solstonetmuxisstillinstalled = solstone per { $literal1 } è ancora installato su questo computer, quindi il terminale resta disattivato per ora

linux.terminal.control.stopold = arresto della vecchia app in corso

linux.terminal.control.thismovessolstonetmuxinto = questa operazione trasferisce solstone per { $literal1 } in questa app e arresta definitivamente la vecchia app. ciò che è ancora in attesa arriva nel tuo diario tramite questa app. ciò che non può arrivare resta su questo computer. se questa app non è ancora abbinata, si abbina con il diario usato da solstone per { $literal1 }. vuoi trasferirlo ora? [y/N]

linux.terminal.control.tmux = { $ws1 }{ $literal2 }: { $value1 }

linux.terminal.control.waitinganswer = { $ws1 }in attesa: { $answer }

linux.terminal.malformedcommand = comando malformato

linux.terminal.state.stoppedbyerrorrestartingerror = arresto per un errore, riavvio in corso: { $error }

linux.terminal.takeover.couldnotremoveerror = non è stato possibile rimuovere { $value1 }: { $error }

linux.terminal.takeover.isnotsolstonetmuxservice = { $value1 } non è il servizio di solstone per { $literal1 }, quindi non è cambiato niente.

linux.terminal.takeoverrunner.couldnotsaveterminalsettings = non è stato possibile salvare le impostazioni del terminale: { $error }

linux.terminal.takeoverrunner.couldnotturnterminalerror = non è stato possibile attivare il terminale: { $error }

linux.terminal.warning = avviso: { $detail }

linux.tray.aboutsolstone = informazioni su solstone

linux.tray.cachexmb = cache: { $value1 } MB

linux.tray.cantcheckwhichsessionisinfront = non è possibile controllare quale sessione è in primo piano

linux.tray.cantreachyourdesktop = non è stato possibile connettersi al tuo desktop

linux.tray.connectedallcaughtup = connesso · tutto in pari

linux.tray.idlescreeninactive = inattivo (schermo non attivo)

linux.tray.n15minutes = 15 minuti

linux.tray.n1hour = 1 ora

linux.tray.n30minutes = 30 minuti

linux.tray.notpaired = non abbinato

linux.tray.notrunning = non in esecuzione

linux.tray.openjournal = apri il diario

linux.tray.opensettings = apri le impostazioni

linux.tray.pausedxmremaining = { $count ->
    [one] in pausa ({ $count } minuto rimanente)
    [many] in pausa ({ $count } minuti rimanenti)
   *[other] in pausa ({ $count } minuti rimanenti)
    }

linux.tray.quitsolstone = esci da solstone

linux.tray.resume = riprendi

linux.tray.resumexmremaining = { $count ->
    [one] riprendi ({ $count } minuto rimanente)
    [many] riprendi ({ $count } minuti rimanenti)
   *[other] riprendi ({ $count } minuti rimanenti)
    }

linux.tray.screenintakecantstart = la ricezione dei contenuti dello schermo non può avviarsi

linux.tray.screenintakecouldntstart = non è stato possibile avviare la ricezione dei contenuti dello schermo

linux.tray.screenneedsattention = lo schermo richiede attenzione

linux.tray.screensharingnotallowed = condivisione dello schermo non consentita

linux.tray.tooltip = { $status }{ $break }{ $health }

linux.tray.untiliresume = finché non riprendo

linux.tray.waitingforscreenintake = in attesa della ricezione dei contenuti dello schermo

linux.tray.waitingforyourdesktop = in attesa del tuo desktop

linux.tray.waitingnoneofyoursessionsisinfront = in attesa (nessuna delle tue sessioni è in primo piano)

linux.tray.waitingyoursessionisntinfront = in attesa (la tua sessione non è in primo piano)

linux.ui.terminalterminalstatus = terminale: { $terminal-status }

linux.window.addmore = aggiungi altro

linux.window.allcaughtup = tutto in pari

linux.window.brightharbor = bright · harbor

linux.window.browsers = browser

linux.window.browsersbreath = sui siti che consenti, l'estensione di solstone prende il testo della pagina e la disposizione approssimativa, e tutto va nel tuo diario.

linux.window.browsersgap = le pagine arrivano dall'estensione di solstone. qui non puoi attivarla o disattivarla.

linux.window.cancel = annulla

linux.window.checkingyourjournal = controllo del tuo diario in corso.

linux.window.choosefiles = scegli i file…

linux.window.choosenewdownloadname = scegli un nuovo nome per conservare il file esistente

linux.window.close = chiudi

linux.window.connectajournal = connetti un diario

linux.window.connected = connesso

linux.window.connection = connessione

linux.window.everythinginyourjournal = è tutto nel tuo diario

linux.window.files = file

linux.window.foregroundtitleurlidle = { $route }; primo piano { $foreground }; titolo { $title }; url { $url }; inattivo { $idle }

linux.window.goesalongwithit = insieme allo schermo

linux.window.help = aiuto

linux.window.home = ‹ inizio

linux.window.home.vcb176487 = inizio

linux.window.import = importazione

linux.window.keptonthiscomputer = tenuto su questo computer

linux.window.kilobytes = { $size } KB

linux.window.lastreached = ultimo contatto

linux.window.lasttakenin = ultimo ingresso

linux.window.leftout = esclusioni

linux.window.megabytes = { $size } MB

linux.window.nothingyet = ancora niente

linux.window.notpaired = non abbinato

linux.window.obsidian = { $literal1 }

linux.window.offsub = attivalo quando vuoi.

linux.window.ok = ok

linux.window.onthisdevice = su questo dispositivo

linux.window.pause = pausa ▾

linux.window.recent = recenti

linux.window.remove = rimuovi

linux.window.remove.vf022f0fa = vuoi rimuovere { $value1 }?

linux.window.resume = riprendi

linux.window.screen = schermo

linux.window.screenaudioandactivitystillon = l'audio e l'attività sono ancora attivi.

linux.window.screenaudiostillon = l'audio è ancora attivo.

linux.window.screenbreath = l'app di solstone prende ciò che c'è sul tuo schermo per il tuo diario. l'attività sul desktop si avvia con lo schermo, a meno che tu non la disattivi qui sotto.

linux.window.screenloginunavailable = non è possibile controllare quale sessione è in primo piano.

linux.window.screenmissingelements = la ricezione dei contenuti dello schermo non può avviarsi: in { $literal1 } mancano questi elementi: { $elements }. installa i plugin { $literal2 }, good e base di { $literal1 } con il tuo gestore di pacchetti, poi scegli riprova.

linux.window.screenmissingelementsx11 = la ricezione dei contenuti dello schermo non può avviarsi: in { $literal1 } mancano questi elementi: { $elements }. installa i plugin good e base di { $literal1 } con il tuo gestore di pacchetti, poi scegli riprova.

linux.window.screenretrying = la ricezione dei contenuti dello schermo non si è avviata al primo tentativo. si riprova tra un momento.

linux.window.screensharingnotallowed = condivisione dello schermo non consentita. scegli riprova per condividere il tuo schermo, oppure disattiva "schermo" per fermare l'attività sul desktop.

linux.window.screensound = l'audio comprende il tuo microfono e ciò che riproduce questo computer. se uno non è disponibile, l'altro continua ad arrivare.

linux.window.screenstartfailed = non è stato possibile avviare la ricezione dei contenuti dello schermo.

linux.window.screenunreachable = non è stato possibile connettersi al tuo desktop.

linux.window.screenwaiting = in attesa di prendere ciò che appare sullo schermo.

linux.window.sidebar = barra laterale

linux.window.sofar = finora

linux.window.somethingyouwereaddingdidntfinish = qualcosa che stavi aggiungendo non è stato salvato del tutto. aggiungilo di nuovo.

linux.window.sources = fonti

linux.window.status = stato

linux.window.status.vaff1290e = ‹ stato

linux.window.technicaldetails = dettagli tecnici

linux.window.terminal = terminale


linux.window.thecopyisalreadygonesothis = la copia non c'è più. questa azione la rimuove solo da qui.

linux.window.thiscomputer = questo computer

linux.window.thisremovesthecopyonthisdevice = questa azione rimuove la copia su questo dispositivo. il tuo diario può ancora importare la copia che ha già.

linux.window.thisremovesthecopyonthisdevice.v558a0c4f = questo rimuove la copia su questo dispositivo, quindi non arriverà nel tuo diario.

linux.window.trying = tentativo in corso…

linux.window.trynow = prova ora

linux.window.updates = aggiornamenti

linux.window.yourjournal = il tuo diario

linux.window.yourjournal.vc43fd4d5 = tuo · diario

linux.import.sizebytes = { $size } B

linux.import.sizekb = { $size } KB

linux.import.sizemb = { $size } MB

linux.import.sizegb = { $size } GB

linux.import.paused = in pausa

linux.import.checkingfile = controllo del file

linux.import.progressof = { $sent } su { $total }

linux.import.progresspercent = { $sent } su { $total } ({ $percent }%)

linux.import.checkingdetail = controllo del file completo

linux.import.pauseddetail = in pausa a { $sent } su { $total }. riprenderà da qui appena il tuo diario sarà pronto.

linux.import.resumingfrom = ripresa da { $sent } su { $total }

linux.import.nospacejournal = al momento non c'è spazio per questo file da { $total }. libera spazio dove tieni il diario o annulla le importazioni incomplete, poi riprova.

linux.import.integritymismatch = il file non è arrivato integro. prova a inviarlo di nuovo.

linux.import.uploadexpired = il tuo diario non ha più questa importazione incompleta. riprova per ricominciare.

linux.import.fileunreadable = non è più possibile leggere la copia su questo dispositivo. rimuovila e scegli di nuovo il file.

linux.import.cancel.a11y = annulla { $name }

linux.export.savingfromjournal = salvataggio di una copia dal tuo diario.

linux.folders.label = cartelle

linux.folders.addfolder = aggiungi una cartella

linux.folders.addfolderplus = + aggiungi una cartella

linux.folders.choosefolder = scegli una cartella

linux.folders.intro = mentre questa fonte è attiva, l'app di solstone prende le modifiche dalle cartelle che scegli e le aggiunge al tuo diario in segmenti di cinque minuti.

linux.folders.oneintro = mentre questa fonte è attiva, l'app di solstone prende le modifiche da { $folder } e le aggiunge al tuo diario in segmenti di cinque minuti.

linux.folders.two = { $first }, { $second }

linux.folders.many = { $count } cartelle

linux.folders.waiting = { $count } in attesa di sincronizzazione

linux.folders.unpaired = le modifiche restano in attesa su questo computer finché non connetti un diario.

linux.folders.journalupdate = in attesa di un aggiornamento del diario. le modifiche restano in attesa su questo computer.

linux.folders.finishsetup = completa la configurazione di { $folder }.

linux.folders.pausedfolder = hai messo in pausa la sincronizzazione di questa cartella. le modifiche restano in attesa su questo computer finché non riprendi.

linux.folders.pausedcomputer = le modifiche restano in attesa su questo computer.

linux.folders.off = questa cartella è disattivata. quello che è già nel tuo diario resta.

linux.folders.stays = quello che è già nel tuo diario resta se elimini un file dalla cartella, metti in pausa o disattivi questa fonte.

linux.folders.otheron = per i file dei tipi che non scegli, anche quelli non riconosciuti, nel tuo diario arrivano solo il nome e i dettagli. lo stesso vale per i file dei tipi scelti troppo grandi o illeggibili.

linux.folders.otheroff = nel tuo diario arrivano solo i tipi che scegli. se un file è troppo grande o illeggibile, arrivano solo il nome e i dettagli.

linux.folders.needattentionmany = { $count } cartelle richiedono attenzione

linux.folders.alreadyadded = { $folder } è già tra le cartelle aggiunte.

linux.folders.openfolder = apri { $folder }

linux.folders.remove = rimuovi cartella

linux.folders.removeheading = vuoi rimuovere { $folder } dall'app di solstone?

linux.folders.removebody = da questa cartella non arriverà più niente nel tuo diario. quello che c'è già nel tuo diario resta e in { $folder } non cambia niente.

linux.folders.overlapbody = i file presenti in entrambe le cartelle potrebbero arrivare due volte nel tuo diario. scegli un'altra cartella o usa comunque questa.

linux.folders.overlapchoose = scegli un'altra cartella

linux.folders.overlapoverride = usa comunque questa cartella

linux.folders.whatcomesin = cosa arriva

linux.folders.kind.notes = note

linux.folders.kind.notes.desc = note markdown e di testo. le modifiche arrivano mentre le fai.

linux.folders.kind.documents = documenti

linux.folders.kind.documents.desc = PDF e documenti più lunghi. le revisioni arrivano dopo un'ora senza salvataggi.

linux.folders.kind.transcripts = trascrizioni

linux.folders.kind.transcripts.desc = sottotitoli e trascrizioni salvate.

linux.folders.kind.screenshots = screenshot

linux.folders.kind.screenshots.desc = screenshot salvati in questa cartella.

linux.folders.kind.photos = foto

linux.folders.kind.photos.desc = foto e altre immagini.

linux.folders.kind.other = altri file (solo nomi e dettagli)

linux.folders.kind.other.desc = programmi di installazione, audio, video e altri file. arrivano solo nomi, dimensioni e dettagli, mai il contenuto dei file.

linux.folders.chooseatleastone = scegli almeno un tipo da importare.

linux.folders.kindsgoingforward = le modifiche ai tipi valgono da ora in poi. quello che è già nel tuo diario resta.

linux.folders.facetheading = faccetta (facoltativa)

linux.folders.facetnone = nessuna

linux.folders.facethelpnone = scegli una faccetta da associare a ogni segmento di questa cartella.

linux.folders.facethelpsetup = ogni segmento di questa cartella va in { $facet }.

linux.folders.facethelpactive = i nuovi segmenti di questa cartella vanno in { $facet }.

linux.folders.facetunpaired = connetti un diario per scegliere una faccetta.

linux.folders.facetjournalupdate = aggiorna il tuo diario per scegliere una faccetta.

linux.folders.facetoffline = faccette non disponibili mentre il tuo diario non è in linea.

linux.folders.preview = anteprima

linux.folders.checkingfolder = controllo della cartella…

linux.folders.previewzero = 0 elementi esistenti selezionati

linux.folders.estheading = stima del lavoro nel tuo diario

linux.folders.estgloss = i file modificati entro 5 minuti condividono un segmento. i file di cui arrivano solo i dettagli non richiedono ragionamenti.

linux.folders.estoffline = la stima non è disponibile mentre il tuo diario non è in linea. puoi comunque confermare e i file resteranno in attesa su questo computer.

linux.folders.scopenote = include le sottocartelle. i download in corso aspettano di finire e i file nascosti vengono ignorati.

linux.folders.nothinguntilconfirm = da questa cartella non arriva niente finché non confermi.

linux.folders.norepeat = gli elementi già nel tuo diario non vengono importati di nuovo.

linux.folders.bringinone = importa 1 elemento

linux.folders.bringinmany = importa { $count } elementi

linux.folders.startfromtoday = inizia da oggi

linux.folders.previewfailed = non è stato possibile leggere questa cartella per contare gli elementi.

linux.folders.bringinolder = importa i file meno recenti

linux.folders.backfillstatus = i giorni meno recenti vengono elaborati dopo quelli recenti. segui l'avanzamento nella pagina stato del tuo diario.

linux.folders.missing = { $folder } non è più su questo computer.

linux.folders.unmounted = { $folder } non è montata al momento.

linux.folders.unreadable = impossibile leggere { $folder }.

linux.folders.cantreadone = non è stato possibile leggere 1 file.

linux.folders.cantreadmany = non è stato possibile leggere { $count } file.

linux.folders.fallbackone = non è stato possibile aggiungere il contenuto di 1 file. sono arrivati solo i suoi dettagli.

linux.folders.fallbackmany = non è stato possibile aggiungere il contenuto di { $count } file. sono arrivati solo i loro dettagli.

linux.folders.refused = l'app di solstone non può aprire questa cartella. scegline un'altra.

linux.folders.allfolders = tutte le cartelle

linux.folders.cli = cartelle: { $state }

linux.folders.mount.heading = file su questa unità montata

linux.folders.mount.toggle = leggi i file da questa unità montata

linux.folders.mount.offnote = leggere un file da un'unità montata può scaricarlo via rete. l'app di solstone aspetta che attivi questa opzione prima di leggere i file dall'unità.

linux.folders.mount.onnote = vengono letti pochi file alla volta, solo se possono rientrare nei tipi e nell'intervallo scelti. le copie nella cache dell'unità restano finché l'unità non le elimina.

linux.folders.mount.waitingoff = { $count ->
    [one] { $formatted } file ({ $size }) in attesa perché la lettura da questa unità montata è disattivata.
    [many] { $formatted } di file ({ $size }) in attesa perché la lettura da questa unità montata è disattivata.
   *[other] { $formatted } file ({ $size }) in attesa perché la lettura da questa unità montata è disattivata.
    }

linux.folders.mount.reading = { $count ->
    [one] lettura di { $formatted } file ({ $size }) da questa unità montata.
    [many] lettura di { $formatted } di file ({ $size }) da questa unità montata.
   *[other] lettura di { $formatted } file ({ $size }) da questa unità montata.
    }

linux.folders.mount.holdmetered = { $count ->
    [one] { $formatted } file ({ $size }) in attesa di una connessione senza limiti di consumo.
    [many] { $formatted } di file ({ $size }) in attesa di una connessione senza limiti di consumo.
   *[other] { $formatted } file ({ $size }) in attesa di una connessione senza limiti di consumo.
    }

linux.folders.mount.holdpowersaver = { $count ->
    [one] { $formatted } file ({ $size }) in attesa che il risparmio energetico sia disattivato.
    [many] { $formatted } di file ({ $size }) in attesa che il risparmio energetico sia disattivato.
   *[other] { $formatted } file ({ $size }) in attesa che il risparmio energetico sia disattivato.
    }

linux.folders.mount.holdsleeping = { $count ->
    [one] { $formatted } file ({ $size }) in attesa che questo computer esca dalla sospensione.
    [many] { $formatted } di file ({ $size }) in attesa che questo computer esca dalla sospensione.
   *[other] { $formatted } file ({ $size }) in attesa che questo computer esca dalla sospensione.
    }

linux.folders.mount.holdbackoff = { $count ->
    [one] { $formatted } file ({ $size }) in attesa di un nuovo tentativo dopo un errore di lettura.
    [many] { $formatted } di file ({ $size }) in attesa di un nuovo tentativo dopo un errore di lettura.
   *[other] { $formatted } file ({ $size }) in attesa di un nuovo tentativo dopo un errore di lettura.
    }

linux.folders.mount.previewoff = { $count ->
    [one] { $formatted } file ({ $size }) non può ancora arrivare perché la lettura da questa unità montata è disattivata.
    [many] { $formatted } di file ({ $size }) non possono ancora arrivare perché la lettura da questa unità montata è disattivata.
   *[other] { $formatted } file ({ $size }) non possono ancora arrivare perché la lettura da questa unità montata è disattivata.
    }

linux.folders.mount.previewon = { $count ->
    [one] include { $formatted } file ({ $size }) da leggere da questa unità montata.
    [many] include { $formatted } di file ({ $size }) da leggere da questa unità montata.
   *[other] include { $formatted } file ({ $size }) da leggere da questa unità montata.
    }

linux.folders.mount.confirmtitle = vuoi leggere i file da questa unità montata?

linux.folders.mount.confirmsize = { $count ->
    [one] consenti all'app di solstone di leggere { $formatted } file (circa { $size }) da questa unità montata e aggiungerlo al tuo diario se corrisponde. la lettura può scaricarlo via rete. vengono letti pochi file alla volta, solo se rientrano nei tipi e nell'intervallo scelti. l'app di solstone elimina la sua copia temporanea quando il file è nel tuo diario. le copie nella cache dell'unità restano finché l'unità non le elimina.
    [many] consenti all'app di solstone di leggere { $formatted } di file (circa { $size }) da questa unità montata e aggiungere quelli corrispondenti al tuo diario. la lettura può scaricarli via rete. vengono letti pochi file alla volta, solo se rientrano nei tipi e nell'intervallo scelti. l'app di solstone elimina la sua copia temporanea quando il file è nel tuo diario. le copie nella cache dell'unità restano finché l'unità non le elimina.
   *[other] consenti all'app di solstone di leggere { $formatted } file (circa { $size }) da questa unità montata e aggiungere quelli corrispondenti al tuo diario. la lettura può scaricarli via rete. vengono letti pochi file alla volta, solo se rientrano nei tipi e nell'intervallo scelti. l'app di solstone elimina la sua copia temporanea quando il file è nel tuo diario. le copie nella cache dell'unità restano finché l'unità non le elimina.
    }

linux.folders.mount.confirmempty = consenti all'app di solstone di leggere da questa unità montata i file della cartella che potrebbero corrispondere alle tue scelte e di aggiungere quelli corrispondenti al tuo diario. la lettura può scaricarli via rete. l'app legge pochi file alla volta, solo dei tipi e dell'intervallo scelti, ed elimina ogni copia temporanea appena il file è nel diario. le copie nella cache dell'unità restano finché l'unità non le elimina.

linux.folders.mount.confirmaction = leggi da questa unità montata

linux.addmore.browseall = sfoglia tutti gli importatori nel tuo diario

linux.addmore.browsealldesc = diari, blog, chat di IA, note e corpo

linux.addmore.checkingstatusnote = controllo dello stato in corso…

linux.addmore.choosefiles = scegli file su questo computer

linux.addmore.choosefilesdesc = PDF, audio, immagini o esportazione di un'app

linux.addmore.devicesunavailable = non è stato possibile caricare quali degli altri tuoi dispositivi usano queste fonti ora.

linux.addmore.empty = nulla corrisponde a "{ $query }".

linux.addmore.guide = guida

linux.addmore.includesfamily = include { $member }

linux.addmore.loadingnote = controllo del tuo diario in corso…

linux.addmore.localbrowsersdesc = pagine sui siti che consenti nei tuoi browser

linux.addmore.localfoldersdesc = note, documenti e immagini dalle cartelle scelte

linux.addmore.localobsidiandesc = note markdown da un vault in locale

linux.addmore.localscreendesc = il tuo schermo e l'attività sul desktop

linux.addmore.localscreenshotsdesc = screenshot salvati su questo computer

linux.addmore.localterminaldesc = sessioni tmux su questo computer

linux.addmore.offlinenote = non è stato possibile connettersi al tuo diario ora. le fonti su questo computer e le importazioni di file funzionano ancora.

linux.addmore.openfailed = non è stato possibile aprire il tuo diario ora. riprova.

linux.addmore.openimports = apri importazioni nel tuo diario

linux.addmore.opensources = apri fonti nel tuo diario

linux.addmore.refusednote = il tuo diario ha smesso di accettare questo computer. abbina di nuovo questo computer per vedere le fonti che vi si connettono, gli importatori di app e le fonti per gli altri tuoi dispositivi.

linux.addmore.searcharia = cerca fonti, app e importazioni

linux.addmore.searchplaceholder = cerca fonti, app o esportazioni

linux.addmore.sectionimports = importa file o da un'altra app

linux.addmore.sectionlocal = su questo computer

linux.addmore.sectionlocalactive = già attive

linux.addmore.sectionotherdevices = disponibili sugli altri tuoi dispositivi

linux.addmore.sectionsyncs = connetti al tuo diario

linux.addmore.servicedownnote = l'app di solstone non è in esecuzione o non risponde ora.

linux.addmore.setup = configura

linux.addmore.unpairednote = connetti un diario per vedere le fonti che vi si connettono, gli importatori di app e le fonti per gli altri tuoi dispositivi.

linux.addmore.unsupportednote = aggiorna il tuo diario per sfogliare qui le fonti e gli importatori del diario.

linux.addmore.usedon = usato su { $devices }

linux.copy.heldinvitechecking = in corso…

linux.copy.heldinvitediscard = scarta invito

linux.copy.heldinviteneedsupdatebody = questo invito richiede una versione più recente del diario che supporti la condivisione. resta salvato su questo dispositivo e non occorre reinviarlo. a diario aggiornato, riprova.

linux.copy.heldinviteneedsupdatetitle = il tuo diario non può ancora aprire questo invito

linux.copy.heldinvitenotreadybody = il tuo diario è ancora in fase di configurazione iniziale o di ripristino. l'invito resta salvato su questo dispositivo e non dovrai fartelo reinviare. completa la procedura nel tuo diario, poi riprova.

linux.copy.heldinvitenotreadytitle = il tuo diario non è ancora pronto

linux.copy.heldinvitestillneedsupdate = controllato ora. il diario non può ancora aprire l'invito.

linux.copy.heldinvitestillnotready = controllato ora. il tuo diario è ancora in configurazione iniziale o in ripristino.

linux.copy.heldinviteunreachable = non è stato possibile controllare il tuo diario. l'invito resta su questo dispositivo. riprova presto.

linux.home.addmoresub = questo computer, il tuo diario, importazioni

linux.home.discoverynotnow = non ora

linux.home.discoveryobsidianheading = trovato su questo computer: Obsidian

linux.home.discoveryobsidianmany =
    { $count ->
         [one] { $display } vault disponibile. scegline uno per portare le note nel tuo diario.
         [many] { $display } di vault disponibili. scegline uno per portare le note nel tuo diario.
        *[other] { $display } vault disponibili. scegline uno per portare le note nel tuo diario.
        }

linux.home.discoveryobsidianone = configura Obsidian per portare le note da { $vault } nel tuo diario.

linux.home.discoveryturnon = configura

linux.import.stageddays =
    { $count ->
         [one] { $display } giorno pronto da rivedere nel tuo diario.
         [many] { $display } di giorni pronti da rivedere nel tuo diario.
        *[other] { $display } giorni pronti da rivedere nel tuo diario.
        }

linux.import.stagedfallback = da rivedere nel tuo diario.

linux.import.stagedfile = { $file } è da rivedere nel tuo diario.

linux.import.stagedthoughts =
    { $count ->
         [one] { $display } ragionamento pronto da rivedere nel tuo diario.
         [many] { $display } di ragionamenti pronti da rivedere nel tuo diario.
        *[other] { $display } ragionamenti pronti da rivedere nel tuo diario.
        }

linux.import.stagedthoughtsdays =
    { $thoughts ->
        [one] { $thoughtsDisplay } ragionamento in { $days ->
            [one] { $daysDisplay } giorno
            [many] { $daysDisplay } di giorni
           *[other] { $daysDisplay } giorni
        } pronto da rivedere nel tuo diario.
        [many] { $thoughtsDisplay } di ragionamenti in { $days ->
            [one] { $daysDisplay } giorno
            [many] { $daysDisplay } di giorni
           *[other] { $daysDisplay } giorni
        } pronti da rivedere nel tuo diario.
       *[other] { $thoughtsDisplay } ragionamenti in { $days ->
            [one] { $daysDisplay } giorno
            [many] { $daysDisplay } di giorni
           *[other] { $daysDisplay } giorni
        } pronti da rivedere nel tuo diario.
        }

linux.home.tile.a11y.hint = apre questo riquadro

linux.home.tile.a11y.kind = riquadro

linux.home.tile.a11y.moved = spostato al posto { $position } di { $count }

linux.home.tile.menu.earlier = sposta prima

linux.home.tile.menu.later = sposta dopo

linux.home.tile.menu.unpin = rimuovi dalla schermata di inizio

linux.home.tile.offline = si apre quando c'è connessione

linux.home.tile.origin.agent = creato da { $agent }

linux.home.tile.origin.file = aggiunto da un file

linux.home.tile.origin.record = da @{ $handle }

linux.home.tile.origin.record.nohandle = un riquadro pubblico

linux.folders.photos.chooseinjournal = scegli cosa importare

linux.folders.photos.chooseolderinjournal = scegli foto meno recenti nel tuo diario

linux.folders.photos.exportgeneric = questa sembra un'esportazione di foto. apri il tuo diario per i dettagli.

linux.folders.photos.exporttakeout = questa sembra un'esportazione di Google Takeout. apri il tuo diario per i dettagli.

linux.folders.photos.futureonlynote = vale per le nuove foto aggiunte d'ora in poi. le foto meno recenti restano come sono, a meno che tu non le analizzi per sceglierle nel tuo diario.

linux.folders.photos.heading = foto in questa cartella

linux.folders.photos.interpretation = che tipo di cartella è

linux.folders.photos.interpretationnote = le raccolte personali di foto permettono al tuo diario di scegliere tra le foto con data in questa cartella. le cartelle miste escludono le foto a meno che non abbiano, oltre a una data, una valutazione positiva, una didascalia o parole chiave, oppure che tu le includa nel tuo diario.

linux.folders.photos.keeporiginals = conserva i file originali delle foto

linux.folders.photos.keeporiginalsnote = per impostazione predefinita entrano piccole copie delle foto scelte. attivando questa opzione vengono conservati i file originali (fino a 64 MB nei formati supportati) per le nuove foto scelte d'ora in poi. le foto già nel tuo diario restano come sono.

linux.folders.photos.mixed = cartella mista

linux.folders.photos.openjournal = apri nel tuo diario

linux.folders.photos.personal = raccolta personale di foto

linux.folders.photos.scanolder = analizza le foto meno recenti

linux.folders.photos.setupintro = l'app di solstone analizza prima i dettagli delle foto così il tuo diario può contare cosa c'è qui. le nuove foto idonee arrivano d'ora in poi, mentre quelle meno recenti restano come sono finché non scegli nel tuo diario fino a quando risalire.

linux.folders.photos.spanactivityonly = questo intervallo copre tutto il resto in questa cartella. le foto meno recenti restano come sono.

linux.folders.photos.status =
    { $count ->
        [one] { $inJournal } su { $selected } foto scelta nel tuo diario
        [many] { $inJournal } su { $selected } di foto scelte nel tuo diario
       *[other] { $inJournal } su { $selected } foto scelte nel tuo diario
    }

linux.folders.photos.statuschoose = scansione completata. apri il tuo diario per vedere i conteggi e scegliere cosa importare.

linux.folders.photos.statusinjournal =
    { $count ->
        [one] { $display } foto nel tuo diario
        [many] { $display } di foto nel tuo diario
       *[other] { $display } foto nel tuo diario
    }

linux.folders.photos.statusnewonlyolder = in attesa di nuove foto. apri il tuo diario per vedere i conteggi e scegliere le foto meno recenti.

linux.folders.photos.statusnone = ancora nessuna foto scelta.

linux.folders.photos.statusolderscanned = foto meno recenti analizzate. apri il tuo diario per vedere i conteggi e scegliere fino a quando risalire.

linux.folders.photos.statusoriginals =
    { $count ->
        [one] { $display } file originale scelto
        [many] { $display } di file originali scelti
       *[other] { $display } file originali scelti
    }

linux.folders.photos.statuspaused = la selezione delle foto è in pausa. non stanno arrivando foto.

linux.folders.photos.statusscanning = scansione dei dettagli delle foto in corso… nessuna foto arriva durante la scansione.

linux.folders.photos.statusscanpaused = scansione delle foto in pausa. riprendi per completare la scansione dei dettagli.

linux.folders.photos.statusundated =
    { $count ->
        [one] { $display } foto senza data di scatto. rivedila nel tuo diario.
        [many] { $display } di foto senza data di scatto. rivedile nel tuo diario.
       *[other] { $display } foto senza data di scatto. rivedile nel tuo diario.
    }

linux.folders.photos.statuswaitingnew = in attesa di nuove foto.

linux.folders.photos.unavailablecount =
    { $count ->
        [one] { $display } foto non disponibile
        [many] { $display } di foto non disponibili
       *[other] { $display } foto non disponibili
    }

linux.folders.photos.useselection = scegli le foto con il tuo diario

linux.folders.photos.useselectionoff = le foto esistenti restano come sono. attivare questa opzione vale solo per le nuove foto aggiunte d'ora in poi.

linux.folders.photos.useselectionon = l'app di solstone legge i dettagli delle foto così il tuo diario può scegliere quali foto importare prima che l'app legga i file completi.

linux.folders.photos.waitingdevice =
    { $count ->
        [one] { $display } foto in attesa su questo computer
        [many] { $display } di foto in attesa su questo computer
       *[other] { $display } foto in attesa su questo computer
    }

linux.import.discovery.a11ydismiss = ignora { $name }

linux.import.discovery.a11yimport = importa { $name }

linux.import.discovery.a11yrecover = mostra di nuovo { $name }

linux.import.discovery.a11yreveal = mostra { $name } nei file

linux.import.discovery.actioncancel = annulla

linux.import.discovery.actioncheckagain = controlla di nuovo

linux.import.discovery.actioncheckanother = controlla un'altra cartella…

linux.import.discovery.actioncheckdefault = controlla { $folder }

linux.import.discovery.actionchecknow = controlla ora

linux.import.discovery.actionchooseanother = scegli un'altra cartella…

linux.import.discovery.actionchoosefolder = scegli una cartella…

linux.import.discovery.actionchooselocal = scegli una cartella locale…

linux.import.discovery.actionclose = chiudi risultati

linux.import.discovery.actiondismiss = ignora

linux.import.discovery.actionimport = importa…

linux.import.discovery.actionreveal = mostra nei file

linux.import.discovery.actionshowagain = mostra di nuovo

linux.import.discovery.actionswitchrepeat = passa i controlli ripetuti a { $folder }

linux.import.discovery.actiontryagain = riprova

linux.import.discovery.actionturnoff = disattiva

linux.import.discovery.alldismissed = tutti i suggerimenti di questo controllo sono stati ignorati.

linux.import.discovery.cancelled = controllo annullato.

linux.import.discovery.checkedheader = cartella { $folder } controllata · { $when }

linux.import.discovery.checkingdetail = lettura dei nomi dei file e degli elenchi nei file ZIP locali.

linux.import.discovery.checkingfolder = controllo di { $folder }…

linux.import.discovery.confirmbtnentire = importa intero file

linux.import.discovery.confirmbtnfile = importa file

linux.import.discovery.confirmbtnleave = lascia qui

linux.import.discovery.confirmdestination = destinazione

linux.import.discovery.confirmhealthsized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione. il tuo diario lo tiene per un'ora così puoi vedere l'anteprima e confermare prima di aggiungere qualcosa, e rimuove automaticamente la copia caricata quando il processo termina.

linux.import.discovery.confirmhealthunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione. il tuo diario lo tiene per un'ora così puoi vedere l'anteprima e confermare prima di aggiungere qualcosa, e rimuove automaticamente la copia caricata quando il processo termina.

linux.import.discovery.confirmmixedbloggersized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo Blogger. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

linux.import.discovery.confirmmixedbloggerunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo Blogger. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

linux.import.discovery.confirmmixedgeminisized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo l'attività Gemini. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione, salvo che l'opzione "conserva gli originali" sia attiva per Gemini nel tuo diario.

linux.import.discovery.confirmmixedgeminiunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo l'attività Gemini. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione, salvo che l'opzione "conserva gli originali" sia attiva per Gemini nel tuo diario.

linux.import.discovery.confirmmixedkeepbloggersized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo Google Keep e Blogger. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

linux.import.discovery.confirmmixedkeepbloggerunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo Google Keep e Blogger. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

linux.import.discovery.confirmmixedkeepsized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo Google Keep. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

linux.import.discovery.confirmmixedkeepunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, anche se questa importazione prende solo Google Keep. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

linux.import.discovery.confirmregularautoremovesized = questo file di { $size } va nel tuo diario per l'elaborazione dell'importazione. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

linux.import.discovery.confirmregularautoremoveunsized = questo file va nel tuo diario per l'elaborazione dell'importazione. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.

linux.import.discovery.confirmregularkeepablesized = questo file di { $size } va nel tuo diario per l'elaborazione dell'importazione. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione, salvo che l'opzione "conserva gli originali" sia attiva per questo formato nel tuo diario.

linux.import.discovery.confirmregularkeepableunsized = questo file va nel tuo diario per l'elaborazione dell'importazione. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione, salvo che l'opzione "conserva gli originali" sia attiva per questo formato nel tuo diario.

linux.import.discovery.defermark = conferma la marca del tuo diario prima di cercare esportazioni. puoi comunque scegliere i file manualmente.

linux.import.discovery.deferoffline = il tuo diario non è raggiungibile ora, quindi questa app non può confermare quali formati di esportazione supporta. scegli i file manualmente o riprova quando c'è connessione.

linux.import.discovery.deferunpaired = connetti un diario per trovare esportazioni qui. il tuo diario indica a questa app quali formati supporta. puoi comunque scegliere i file manualmente.

linux.import.discovery.deferunsupported = aggiorna il tuo diario per trovare esportazioni supportate qui. puoi comunque scegliere i file manualmente.

linux.import.discovery.detailsb1 = guarda solo i file direttamente nella cartella scelta e gli elenchi di file nei file ZIP locali presenti.

linux.import.discovery.detailsb2 = non legge mai il contenuto degli elementi, non estrae archivi e non invia nomi di file, percorsi o corrispondenze fuori da questo computer.

linux.import.discovery.detailsb3 = salta i segnaposto solo cloud, i download attivi, i file nascosti, i collegamenti e gli archivi crittografati o illeggibili.

linux.import.discovery.detailsb4 = resta separato dalle cartelle in sincronizzazione; disattivare il controllo le lascia intatte.

linux.import.discovery.detailstoggle = che cosa guarda il controllo

linux.import.discovery.dismissedtoggle = ignorati ({ $count })

linux.import.discovery.emptyclean = nessuna esportazione supportata trovata in { $folder }.

linux.import.discovery.emptypartial = nessuna esportazione supportata trovata in { $folder }, ma non è stato possibile controllare alcuni elementi.

linux.import.discovery.heading = trova esportazioni

linux.import.discovery.issueaccess = l'app di solstone non è riuscita ad aprire questo elemento. controlla i permessi della cartella o scegli un'altra cartella.

linux.import.discovery.issuechanged = questo elemento è cambiato dall'ultimo controllo. rivedi i dettagli aggiornati e scegli di nuovo.

linux.import.discovery.issuefailed = non è stato possibile preparare questo elemento per l'importazione. controlla di nuovo e riprova.

linux.import.discovery.issuegone = quell'elemento non è più in { $folder }. controlla di nuovo per aggiornare l'elenco.

linux.import.discovery.issueunavailable = non è stato possibile confermare il tuo diario per questa importazione. controlla la connessione con il diario e riprova.

linux.import.discovery.kindblogger = possibile esportazione Blogger

linux.import.discovery.kindchat = possibile esportazione chat

linux.import.discovery.kindenex = possibile esportazione Evernote

linux.import.discovery.kindgemini = possibile esportazione di attività Gemini

linux.import.discovery.kindhealth = possibile esportazione Apple Health

linux.import.discovery.kindjournal = possibile esportazione Apple Journal

linux.import.discovery.kindkeep = possibile esportazione Google Keep

linux.import.discovery.kindkeepblogger = possibile esportazione Google Keep e Blogger

linux.import.discovery.metasized = { $folder } · { $size } · { $date }

linux.import.discovery.metaunsized = { $folder } · { $date }

linux.import.discovery.mixedcaveatgemini = ZIP misto · scegliendo questo l'intero file va al tuo diario per l'elaborazione dell'importazione; il tuo diario rimuove la copia caricata al termine, salvo che l'opzione "conserva gli originali" sia attiva per Gemini.

linux.import.discovery.mixedcaveattakeout = ZIP misto · scegliendo questo l'intero file va al tuo diario per l'elaborazione dell'importazione; il tuo diario rimuove la copia caricata al termine.
linux.import.discovery.actionimportkeep = importa Google Keep…
linux.import.discovery.actionimportblogger = importa Blogger…
linux.import.discovery.actionimportkeepblogger = importa Google Keep e Blogger…
linux.import.discovery.a11yimportkeep = importa Google Keep da { $name }
linux.import.discovery.a11yimportblogger = importa Blogger da { $name }
linux.import.discovery.a11yimportkeepblogger = importa Google Keep e Blogger da { $name }
linux.import.discovery.reasonphotoskeep = l'elenco ZIP corrisponde a Google Foto e Google Keep.
linux.import.discovery.reasonphotosblogger = l'elenco ZIP corrisponde a Google Foto e Blogger.
linux.import.discovery.reasonphotoskeepblogger = l'elenco ZIP corrisponde a Google Foto, Google Keep e Blogger.
linux.import.discovery.mixedcaveatphotosdualkeep = la scansione delle foto avviene dove si trova il file, senza copiarlo per intero, e arrivano solo le foto memorabili. per importare Google Keep, l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso, e arriva solo Google Keep.
linux.import.discovery.mixedcaveatphotosdualblogger = la scansione delle foto avviene dove si trova il file, senza copiarlo per intero, e arrivano solo le foto memorabili. per importare Blogger, l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso, e arriva solo Blogger.
linux.import.discovery.mixedcaveatphotosdualkeepblogger = la scansione delle foto avviene dove si trova il file, senza copiarlo per intero, e arrivano solo le foto memorabili. per importare Google Keep e Blogger, l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso, e arrivano solo Google Keep e Blogger.
linux.import.discovery.mixedcaveatphotosnoteskeep = ZIP misto · se scegli questo, l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Google Keep, mai Google Foto, e il tuo diario rimuove la copia caricata al termine.
linux.import.discovery.mixedcaveatphotosnotesblogger = ZIP misto · se scegli questo, l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Blogger, mai Google Foto, e il tuo diario rimuove la copia caricata al termine.
linux.import.discovery.mixedcaveatphotosnoteskeepblogger = ZIP misto · se scegli questo, l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Google Keep e Blogger, mai Google Foto, e il tuo diario rimuove la copia caricata al termine.
linux.import.discovery.confirmwithphotoskeepsized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Google Keep, mai Google Foto. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.
linux.import.discovery.confirmwithphotoskeepunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Google Keep, mai Google Foto. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.
linux.import.discovery.confirmwithphotosbloggersized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Blogger, mai Google Foto. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.
linux.import.discovery.confirmwithphotosbloggerunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Blogger, mai Google Foto. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.
linux.import.discovery.confirmwithphotoskeepbloggersized = l'intero file di { $size } va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Google Keep e Blogger, mai Google Foto. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.
linux.import.discovery.confirmwithphotoskeepbloggerunsized = l'intero file va nel tuo diario per l'elaborazione dell'importazione, Google Foto incluso. questa importazione prende solo Google Keep e Blogger, mai Google Foto. il tuo diario lo controlla e rimuove automaticamente la copia caricata al termine dell'importazione.
linux.import.discovery.confirmbtnsendentire = invia intero file

linux.import.discovery.onetimeaccess = l'app di solstone non è riuscita ad aprire { $folder }. controlla i permessi della cartella o scegli un'altra cartella.

linux.import.discovery.onetimecloudbody = prova un'altra cartella su questo computer o scegli manualmente il file di esportazione.

linux.import.discovery.onetimecloudheadline = l'app di solstone non può controllare { $folder }

linux.import.discovery.otherheader = controllo singolo · { $folder }

linux.import.discovery.othersubnote = i controlli ripetuti restano su { $repeatfolder }.

linux.import.discovery.overlaponetime = { $folder } è anche in sincronizzazione nella sezione cartelle. cercare esportazioni qui è separato e lascia intatta la sincronizzazione nella sezione cartelle.

linux.import.discovery.overlaprepeat = { $folder } è anche in sincronizzazione nella sezione cartelle. cercare esportazioni qui è separato; disattivarlo lascia la sincronizzazione attiva nella sezione cartelle.

linux.import.discovery.oversizechip = troppo grande

linux.import.discovery.oversizedetailsized = { $size } · questo file supera il limite di importazione di { $limit }. se il servizio offre esportazioni più piccole, richiedine una più piccola.

linux.import.discovery.oversizedetailunsized = questo file supera il limite di importazione di { $limit }. se il servizio offre esportazioni più piccole, richiedine una più piccola.

linux.import.discovery.pausedaccessbody = i suggerimenti precedenti sono stati nascosti. ripristina l'accesso o scegli un'altra cartella per riprendere i controlli.

linux.import.discovery.pausedaccessheadline = controllo in pausa · l'app di solstone non può accedere a { $folder }

linux.import.discovery.pausedcloudbody = prova un'altra cartella su questo computer o scegli manualmente il file di esportazione da { $folder }.

linux.import.discovery.pausedcloudheadline = controllo in pausa · l'app di solstone non può controllare { $folder }

linux.import.discovery.reasonblogger = l'elenco ZIP corrisponde a un'esportazione Blogger.

linux.import.discovery.reasonchat = l'elenco ZIP include conversations.json. il tuo diario capisce se è ChatGPT o Claude.

linux.import.discovery.reasonenex = file .enex.

linux.import.discovery.reasongemini = l'elenco ZIP corrisponde a un'esportazione di attività Gemini.

linux.import.discovery.reasonhealth = l'elenco ZIP corrisponde a un'esportazione Apple Health.

linux.import.discovery.reasonjournalfolder = la cartella corrisponde alla struttura di un'esportazione Apple Journal.

linux.import.discovery.reasonjournalzip = l'elenco ZIP corrisponde a un'esportazione Apple Journal.

linux.import.discovery.reasonkeep = l'elenco ZIP corrisponde a un'esportazione Google Keep.

linux.import.discovery.reasonkeepblogger = l'elenco ZIP corrisponde a Google Keep e Blogger.

linux.import.discovery.reasonmixedblogger = l'elenco ZIP corrisponde a Blogger insieme ad altri file.

linux.import.discovery.reasonmixedgemini = l'elenco ZIP corrisponde ad attività Gemini insieme ad altri file.

linux.import.discovery.reasonmixedkeep = l'elenco ZIP corrisponde a Google Keep insieme ad altri file.

linux.import.discovery.reasonmixedkeepblogger = l'elenco ZIP corrisponde a Google Keep e Blogger insieme ad altri file.

linux.import.discovery.repeatactiveidle = controllo automatico di { $folder }

linux.import.discovery.repeatmeta = ultimo controllo { $when }

linux.import.discovery.repeatmetapartial = ultimo controllo { $when } · alcuni elementi saltati

linux.import.discovery.repeatoptinempty = se hai richiesto un'esportazione che non è ancora arrivata, l'app di solstone può ricontrollare { $folder } al suo avvio, al risveglio di questo computer, quando apri importazione e circa ogni 15 minuti mentre l'app è in esecuzione. i controlli ripetuti leggono anche qui gli elenchi di file nei file ZIP locali e mostrano un conteggio su importazione quando arriva una nuova esportazione.

linux.import.discovery.repeatoptinenable = continua a controllare { $folder }

linux.import.discovery.repeatoptinheading = continuare a controllare { $folder }?

linux.import.discovery.repeatoptinmatches = l'app di solstone può ricontrollare { $folder } al suo avvio, al risveglio di questo computer, quando apri importazione e circa ogni 15 minuti mentre l'app è in esecuzione. i controlli ripetuti leggono anche qui gli elenchi di file nei file ZIP locali. i risultati di questo controllo restano così come sono; solo le nuove esportazioni che arrivano dopo mostrano un conteggio su importazione.

linux.import.discovery.repeatoptinnotnow = non ora

linux.import.discovery.scopedefault = controlla { $folder } per cercare esportazioni che il tuo diario può importare. il controllo legge i nomi dei file e gli elenchi di file nei file ZIP locali presenti, inclusi ZIP non correlati; il contenuto degli elementi resta chiuso e nulla va nel tuo diario finché non scegli un elemento.

linux.import.discovery.scopemanual = scegli una cartella locale in cui cercare esportazioni che il tuo diario può importare. il controllo legge i nomi dei file e gli elenchi di file nei file ZIP locali presenti, inclusi ZIP non correlati; il contenuto degli elementi resta chiuso e nulla va nel tuo diario finché non scegli un elemento.

linux.import.discovery.skippedbody = l'app di solstone salta i segnaposto cloud così nulla si scarica da solo, insieme a download attivi, collegamenti, elementi nascosti, file ZIP crittografati o illeggibili, archivi oltre il limite di elenco e gli elementi restanti se una cartella molto grande raggiunge il limite di controllo.

linux.import.discovery.skippedcounted = { $count ->
    [one] saltato { $count } elemento in { $folder } che non è stato possibile controllare.
    [many] saltati { $count } di elementi in { $folder } che non è stato possibile controllare.
   *[other] saltati { $count } elementi in { $folder } che non è stato possibile controllare.
}

linux.import.discovery.skippedlimit = non è stato possibile controllare alcuni elementi in { $folder }.

linux.import.discovery.skippedtoggle = perché alcuni elementi sono stati saltati

linux.import.discovery.splitgap = { $count ->
    [one] manca la parte { $missing } qui e il numero totale di parti non è noto. l'app di solstone non unisce le parti automaticamente.
    [many] mancano le parti { $missing } qui e il numero totale di parti non è noto. l'app di solstone non unisce le parti automaticamente.
   *[other] mancano le parti { $missing } qui e il numero totale di parti non è noto. l'app di solstone non unisce le parti automaticamente.
}

linux.import.discovery.splitguidance = per importare in modo pulito, richiedi un'esportazione Google Takeout più piccola con il solo prodotto che vuoi.

linux.import.discovery.splitheading = { $count ->
    [one] possibile esportazione divisa · { $count } parte trovata
    [many] possibile esportazione divisa · { $count } di parti trovate
   *[other] possibile esportazione divisa · { $count } parti trovate
}

linux.import.discovery.splitunknown = { $count ->
    [one] è presente solo la parte { $parts } qui e il numero totale di parti non è noto. l'app di solstone non unisce le parti automaticamente.
    [many] sono presenti solo le parti { $parts } qui e il numero totale di parti non è noto. l'app di solstone non unisce le parti automaticamente.
   *[other] sono presenti solo le parti { $parts } qui e il numero totale di parti non è noto. l'app di solstone non unisce le parti automaticamente.
}

linux.import.discovery.stopped = controllo di { $folder } interrotto; cancellati i suggerimenti salvati e l'elenco degli elementi ignorati. le importazioni già scelte non cambiano.

linux.import.discovery.switchbody = il controllo di { $oldfolder } si fermerà e gli elementi ignorati salvati verranno cancellati. le importazioni già scelte non cambiano.

linux.import.discovery.switchconfirm = cambia cartella

linux.import.discovery.switchheading = passare i controlli ripetuti a { $newfolder }?

linux.import.discovery.switchkeep = tieni { $oldfolder }

linux.import.discovery.xdghome = su questo computer non è impostata una cartella Download separata. l'app di solstone non controlla l'intera cartella personale; scegli invece una cartella specifica.

linux.import.tilediscovery = { $count ->
    [one] { $count } possibile esportazione
    [many] { $count } di possibili esportazioni
   *[other] { $count } possibili esportazioni
}

linux.import.tilediscoverya11y = { $count ->
    [one] importazione, { $count } possibile esportazione
    [many] importazione, { $count } di possibili esportazioni
   *[other] importazione, { $count } possibili esportazioni
}

linux.window.takeoutphotos.action.addmissingparts = aggiungi le parti mancanti…
linux.window.takeoutphotos.action.addmoreparts = aggiungi altre parti…
linux.window.takeoutphotos.action.cancel = annulla
linux.window.takeoutphotos.action.cancelimport = annulla l'importazione
linux.window.takeoutphotos.action.cancelscan = annulla la scansione
linux.window.takeoutphotos.action.chooseanotherfolder = scegli un'altra cartella…
linux.window.takeoutphotos.action.choosearchives = scegli le parti dell'archivio compresso…
linux.window.takeoutphotos.action.chooseexporttoresume = scegli l'esportazione per riprendere…
linux.window.takeoutphotos.action.choosefolder = scegli una cartella decompressa…
linux.window.takeoutphotos.action.close = chiudi
linux.window.takeoutphotos.action.dismiss = ignora
linux.window.takeoutphotos.action.done = fatto
linux.window.takeoutphotos.action.locateexport = individua l'esportazione…
linux.window.takeoutphotos.action.openreview = rivedi nel tuo diario
linux.window.takeoutphotos.action.openupdates = apri aggiornamenti
linux.window.takeoutphotos.action.remove = rimuovi
linux.window.takeoutphotos.action.removea11y = rimuovi { $name } dalla selezione
linux.window.takeoutphotos.action.rescantoresume = riesegui la scansione per riprendere
linux.window.takeoutphotos.action.scanagain = scansiona di nuovo
linux.window.takeoutphotos.action.scanexport = scansiona l'esportazione
linux.window.takeoutphotos.action.startfreshscan = avvia una nuova scansione
linux.window.takeoutphotos.action.stophere = fermati qui
linux.window.takeoutphotos.action.tryagain = riprova
linux.window.takeoutphotos.action.viewinjournal = vedi nel tuo diario
linux.window.takeoutphotos.availability.featuredisabled = la scansione delle foto di Google Takeout non è ancora pronta in questa build. la tua esportazione resta dov'è e non viene copiata.
linux.window.takeoutphotos.availability.markunconfirmed = conferma la marca del tuo diario prima di scansionare un'esportazione di Google Takeout. nulla va nel tuo diario finché non lo fai.
linux.window.takeoutphotos.availability.offline = in questo momento non ci si può connettere al tuo diario. l'app di solstone ha bisogno che il tuo diario scelga quali foto memorabili importare. riprova una volta stabilita la connessione.
linux.window.takeoutphotos.availability.serviceunavailable = la scansione delle foto di Google Takeout non è disponibile in questo momento. la tua esportazione resta dov'è e non viene copiata.
linux.window.takeoutphotos.availability.unpaired = connetti un diario per importare le foto di Google Takeout. il tuo diario sceglie quali foto memorabili importare.
linux.window.takeoutphotos.cancelconfirm.heading = interrompere l'importazione delle foto?
linux.window.takeoutphotos.cancelconfirm.keepgoing = continua
linux.window.takeoutphotos.cancelconfirm.matched = { $count ->
    [one] 1 foto corrispondeva già a una foto nel tuo diario e resta collegata.
    [many] { $display } di foto corrispondevano già a foto nel tuo diario e restano collegate.
   *[other] { $display } foto corrispondevano già a foto nel tuo diario e restano collegate.
}
linux.window.takeoutphotos.cancelconfirm.received = { $count ->
    [one] 1 foto è già arrivata nel tuo diario e resta lì; puoi rivedere questa importazione o eliminare singole foto nel tuo diario.
    [many] { $display } di foto sono già arrivate nel tuo diario e restano lì; puoi rivedere questa importazione o eliminare singole foto nel tuo diario.
   *[other] { $display } foto sono già arrivate nel tuo diario e restano lì; puoi rivedere questa importazione o eliminare singole foto nel tuo diario.
}
linux.window.takeoutphotos.cancelconfirm.remaining = { $count ->
    [one] 1 foto rimanente non verrà importata.
    [many] { $display } di foto rimanenti non verranno importate.
   *[other] { $display } foto rimanenti non verranno importate.
}
linux.window.takeoutphotos.cancelconfirm.stop = interrompi l'importazione delle foto
linux.window.takeoutphotos.cancelconfirm.untouched = la tua esportazione resta intatta.
linux.window.takeoutphotos.cancelled.bodynone = non è stato aggiunto nulla al tuo diario. la tua esportazione resta dov'è.
linux.window.takeoutphotos.cancelled.heading = importazione annullata
linux.window.takeoutphotos.cancelled.nomore = non verranno importate altre foto. la tua esportazione resta dov'è.
linux.window.takeoutphotos.cancelled.received = { $count ->
    [one] 1 foto già arrivata resta nel tuo diario.
    [many] { $display } di foto già arrivate restano nel tuo diario.
   *[other] { $display } foto già arrivate restano nel tuo diario.
}
linux.window.takeoutphotos.cancelled.stoppedheading = importazione interrotta
linux.window.takeoutphotos.completed.availability = { $count ->
    [one] se il tuo diario la conserva, la foto compare nel giorno corrispondente appena il tuo diario la descrive.
    [many] le foto che il tuo diario conserva compaiono nei rispettivi giorni appena il tuo diario le descrive.
   *[other] le foto che il tuo diario conserva compaiono nei rispettivi giorni appena il tuo diario le descrive.
}
linux.window.takeoutphotos.completed.localdups = { $count ->
    [one] 1 copia duplicata in questa esportazione è stata accorpata in locale.
    [many] { $display } di copie duplicate in questa esportazione sono state accorpate in locale.
   *[other] { $display } copie duplicate in questa esportazione sono state accorpate in locale.
}
linux.window.takeoutphotos.completed.maincopyplain = la tua esportazione resta dov'è e rimane la tua copia principale.
linux.window.takeoutphotos.completed.maincopyreceived = la tua esportazione resta dov'è e rimane la tua copia principale. puoi rivedere questa importazione o eliminare singole foto nel tuo diario.
linux.window.takeoutphotos.completed.matched.allbody = { $count ->
    [one] l'unica foto scelta corrispondeva a una foto già nel tuo diario ed è stata collegata senza aggiungere un'altra copia.
    [many] tutte le { $display } foto scelte corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
   *[other] tutte le { $display } foto scelte corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
}
linux.window.takeoutphotos.completed.matched.heading = corrispondenza trovata per le foto di Google Takeout
linux.window.takeoutphotos.completed.matched.partialbody = { $count ->
    [one] 1 foto scelta corrispondeva a una foto già nel tuo diario ed è stata collegata senza aggiungere un'altra copia.
    [many] { $display } di foto scelte corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
   *[other] { $display } foto scelte corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
}
linux.window.takeoutphotos.completed.otherleftout = { $count ->
    [one] 1 altra foto scelta era già stata esclusa nel tuo diario ed è rimasta esclusa.
    [many] { $display } di altre foto scelte erano già state escluse nel tuo diario e sono rimaste escluse.
   *[other] { $display } altre foto scelte erano già state escluse nel tuo diario e sono rimaste escluse.
}
linux.window.takeoutphotos.completed.othermatched = { $count ->
    [one] 1 altra foto scelta corrispondeva a una foto già nel tuo diario ed è stata collegata senza aggiungere un'altra copia.
    [many] { $display } di altre foto scelte corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
   *[other] { $display } altre foto scelte corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
}
linux.window.takeoutphotos.completed.othersuppressed = { $count ->
    [one] 1 altra foto scelta era già stata rimossa dal tuo diario ed è rimasta esclusa.
    [many] { $display } di altre foto scelte erano già state rimosse dal tuo diario e sono rimaste escluse.
   *[other] { $display } altre foto scelte erano già state rimosse dal tuo diario e sono rimaste escluse.
}
linux.window.takeoutphotos.completed.received.heading = foto di Google Takeout ricevute
linux.window.takeoutphotos.completed.received.plain = { $count ->
    [one] 1 foto è arrivata nel tuo diario.
    [many] { $display } di foto sono arrivate nel tuo diario.
   *[other] { $display } foto sono arrivate nel tuo diario.
}
linux.window.takeoutphotos.completed.received.single = { $count ->
    [one] 1 foto è arrivata nel tuo diario ({ $date }).
    [many] { $display } di foto sono arrivate nel tuo diario ({ $date }).
   *[other] { $display } foto sono arrivate nel tuo diario ({ $date }).
}
linux.window.takeoutphotos.completed.received.span = { $display } foto sono arrivate nel tuo diario ({ $earliest } – { $latest }).
linux.window.takeoutphotos.completed.stayedout.allleftout = { $count ->
    [one] l'unica foto scelta era già stata esclusa nel tuo diario ed è rimasta esclusa.
    [many] tutte le { $display } foto scelte erano già state escluse nel tuo diario e sono rimaste escluse.
   *[other] tutte le { $display } foto scelte erano già state escluse nel tuo diario e sono rimaste escluse.
}
linux.window.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
    [one] l'unica foto scelta era già stata rimossa dal tuo diario ed è rimasta esclusa.
    [many] tutte le { $display } foto scelte erano già state rimosse dal tuo diario e sono rimaste escluse.
   *[other] tutte le { $display } foto scelte erano già state rimosse dal tuo diario e sono rimaste escluse.
}
linux.window.takeoutphotos.completed.stayedout.heading = nessuna nuova foto aggiunta
linux.window.takeoutphotos.destination = destinazione
linux.window.takeoutphotos.details.leftoutreceipt = { $count ->
    [one] 1 già esclusa nel tuo diario (rimasta esclusa)
    [many] { $display } già escluse nel tuo diario (rimaste escluse)
   *[other] { $display } già escluse nel tuo diario (rimaste escluse)
}
linux.window.takeoutphotos.details.linked = { $count ->
    [one] 1 foto corrispondente a una già presente nel tuo diario (collegata)
    [many] { $display } di foto corrispondenti a foto già presenti nel tuo diario (collegate)
   *[other] { $display } foto corrispondenti a foto già presenti nel tuo diario (collegate)
}
linux.window.takeoutphotos.details.localdups = { $count ->
    [one] 1 copia duplicata accorpata nell'esportazione
    [many] { $display } di copie duplicate accorpate nell'esportazione
   *[other] { $display } copie duplicate accorpate nell'esportazione
}
linux.window.takeoutphotos.details.otherleftout = { $count ->
    [one] 1 altro elemento escluso
    [many] { $display } di altri elementi esclusi
   *[other] { $display } altri elementi esclusi
}
linux.window.takeoutphotos.details.summary = dettagli dell'importazione
linux.window.takeoutphotos.details.suppressed = { $count ->
    [one] 1 già rimossa dal tuo diario (rimasta esclusa)
    [many] { $display } già rimosse dal tuo diario (rimaste escluse)
   *[other] { $display } già rimosse dal tuo diario (rimaste escluse)
}
linux.window.takeoutphotos.details.unreadable = { $count ->
    [one] 1 elemento illeggibile saltato
    [many] { $display } di elementi illeggibili saltati
   *[other] { $display } elementi illeggibili saltati
}
linux.window.takeoutphotos.details.unsupported = { $count ->
    [one] 1 foto in un formato non supportato saltata
    [many] { $display } di foto in formati non supportati saltate
   *[other] { $display } foto in formati non supportati saltate
}
linux.window.takeoutphotos.empty.noeligible.body = l'app di solstone non ha trovato foto JPEG o PNG idonee da controllare in questa esportazione. la tua esportazione resta intatta.
linux.window.takeoutphotos.empty.noeligible.heading = nessuna foto idonea da controllare
linux.window.takeoutphotos.empty.nomemorable.body = { $count ->
    [one] nessuna foto memorabile trovata su 1 foto controllata. la tua esportazione resta intatta.
    [many] nessuna foto memorabile trovata su { $display } di foto controllate. la tua esportazione resta intatta.
   *[other] nessuna foto memorabile trovata su { $display } foto controllate. la tua esportazione resta intatta.
}
linux.window.takeoutphotos.empty.nomemorable.heading = nessuna foto memorabile da importare
linux.window.takeoutphotos.empty.nophotos.body = l'app di solstone non ha trovato file di foto da controllare in questa esportazione. la tua esportazione resta intatta.
linux.window.takeoutphotos.empty.nophotos.heading = nessuna foto trovata da controllare
linux.window.takeoutphotos.failed.archive.body = una o più parti dell'archivio compresso sembrano danneggiate o incomplete. scarica di nuovo la parte interessata o richiedi una nuova esportazione da Google Takeout, poi riprova. non è stato copiato nulla.
linux.window.takeoutphotos.failed.archive.bodypartial = una o più parti dell'archivio compresso sembrano danneggiate o incomplete. scarica di nuovo la parte interessata o richiedi una nuova esportazione da Google Takeout, poi riesegui la scansione per importare le foto rimanenti. la tua esportazione resta dov'è.
linux.window.takeoutphotos.failed.archive.heading = non è stato possibile leggere questo archivio compresso
linux.window.takeoutphotos.failed.encrypted.body = l'app di solstone non può scansionare un archivio compresso protetto da password. decomprimilo prima e scegli invece la cartella. non è stato copiato nulla.
linux.window.takeoutphotos.failed.encrypted.heading = non è stato possibile leggere l'archivio compresso cifrato
linux.window.takeoutphotos.failed.folder.body = l'app di solstone non ha potuto finire di leggere questa cartella. controlla che contenga file locali leggibili e che non ci siano collegamenti, alias o segnaposto di file disponibili solo nel cloud, poi riprova. non è stato copiato nulla.
linux.window.takeoutphotos.failed.folder.bodypartial = l'app di solstone non ha potuto finire di leggere questa cartella. controlla che contenga file locali leggibili e che non ci siano collegamenti, alias o segnaposto di file disponibili solo nel cloud, poi riesegui la scansione per importare le foto rimanenti. la tua esportazione resta dov'è.
linux.window.takeoutphotos.failed.folder.heading = non è stato possibile leggere questa cartella di esportazione
linux.window.takeoutphotos.failed.generic.body = qualcosa è andato storto prima che l'importazione finisse. la tua esportazione resta dov'è e non viene copiata.
linux.window.takeoutphotos.failed.generic.bodymsg = { $errorMessage } la tua esportazione resta dov'è e non viene copiata.
linux.window.takeoutphotos.failed.generic.bodypartial = qualcosa è andato storto prima che l'importazione finisse. la tua esportazione resta dov'è.
linux.window.takeoutphotos.failed.generic.bodypartialmsg = { $errorMessage } la tua esportazione resta dov'è.
linux.window.takeoutphotos.failed.generic.heading = non è stato possibile completare l'importazione delle foto di Google Takeout
linux.window.takeoutphotos.failed.limit.body = questa esportazione contiene più file o dati di quanti ne possa gestire una singola importazione dalla posizione attuale. richiedi a Google Takeout un'esportazione completa con meno dati invece di escludere parti numerate. non è stato copiato nulla.
linux.window.takeoutphotos.failed.limit.bodypartial = questa esportazione ha superato il limite per una singola importazione dalla posizione attuale. richiedi a Google Takeout un'esportazione completa con meno dati invece di escludere parti numerate. la tua esportazione resta dov'è.
linux.window.takeoutphotos.failed.limit.heading = l'esportazione è troppo grande per importarla tutta in una volta
linux.window.takeoutphotos.failed.limittgz.body = questa esportazione TGZ ha superato il limite per un'importazione TGZ. decomprimila prima e scegli la cartella, oppure richiedi a Google Takeout un'esportazione ZIP o un'esportazione completa con meno dati. non è stato copiato nulla.
linux.window.takeoutphotos.failed.limittgz.bodypartial = questa esportazione TGZ ha superato il limite per un'importazione TGZ. decomprimila prima e scegli la cartella, oppure richiedi a Google Takeout un'esportazione ZIP o un'esportazione completa con meno dati per importare le foto rimanenti. la tua esportazione resta dov'è.
linux.window.takeoutphotos.failed.limittgz.heading = l'esportazione è troppo grande per un'importazione TGZ
linux.window.takeoutphotos.failed.space.body = libera spazio dove si trova il tuo diario, poi ricomincia. la tua esportazione resta dov'è.
linux.window.takeoutphotos.failed.space.bodypartial = libera spazio dove si trova il tuo diario, poi riesegui la scansione della tua esportazione invariata per importare il resto. la tua esportazione resta dov'è.
linux.window.takeoutphotos.failed.space.heading = spazio insufficiente per il tuo diario
linux.window.takeoutphotos.heading = foto di Google Takeout
linux.window.takeoutphotos.how.b1 = l'app di solstone legge in locale questi dati dalle parti ZIP o TGZ della tua esportazione o da una cartella di esportazione decompressa: le date e le posizioni delle foto, quali foto sono tra i preferiti e quali elementi sono screenshot, sono condivisi o si trovano nel cestino.
linux.window.takeoutphotos.how.b2 = il tuo diario si basa solo su quei dettagli per scegliere quali foto memorabili associare alle tue giornate; i percorsi dei file, i nomi dei file, i nomi degli album e gli elenchi di persone restano su questo computer.
linux.window.takeoutphotos.how.b3 = finché non confermi, il contenuto visivo delle foto non arriva nel tuo diario. dopo la conferma arrivano solo copie di piccole dimensioni delle foto scelte.
linux.window.takeoutphotos.how.b4 = le foto condivise restano escluse a meno che tu non le abbia aggiunte ai preferiti.
linux.window.takeoutphotos.how.b5 = questa versione legge le foto JPEG e PNG; i video vengono saltati e altri formati di foto come HEIC vengono saltati e conteggiati.
linux.window.takeoutphotos.how.b6 = dopo la tua conferma, gli archivi compressi TGZ richiedono un secondo passaggio di lettura in locale per le foto scelte.
linux.window.takeoutphotos.how.b7 = i segnaposto dei file disponibili solo nel cloud non vengono scaricati e questa funzione non accede mai a Google né continua a controllare da sola la tua esportazione.
linux.window.takeoutphotos.how.trigger = come funziona la scansione
linux.window.takeoutphotos.interrupted.changedheading = in pausa · esportazione modificata
linux.window.takeoutphotos.interrupted.changedscanbody = poiché l'esportazione è cambiata durante la scansione, avvia una nuova scansione. non è entrato nulla nel tuo diario.
linux.window.takeoutphotos.interrupted.changedtransferbody = poiché l'esportazione è cambiata dopo la scansione, avvia una nuova scansione per importare le foto rimanenti.
linux.window.takeoutphotos.interrupted.errorbodyinplace = qualcosa ha interrotto questa importazione prima che finisse. riesegui la scansione della tua esportazione invariata e conferma di nuovo per importare le foto rimanenti.
linux.window.takeoutphotos.interrupted.errorbodyinplacemsg = { $errorMessage } riesegui la scansione della tua esportazione invariata e conferma di nuovo per importare le foto rimanenti.
linux.window.takeoutphotos.interrupted.errorbodyrechoose = qualcosa ha interrotto questa importazione prima che finisse. scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione delle foto rimanenti.
linux.window.takeoutphotos.interrupted.errorbodyrechoosemsg = { $errorMessage } scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione delle foto rimanenti.
linux.window.takeoutphotos.interrupted.missingbody = riconnetti l'unità o individua l'esportazione invariata per rieseguire la scansione e finire di importare il resto.
linux.window.takeoutphotos.interrupted.missingheading = non è stato possibile riprendere · esportazione non trovata
linux.window.takeoutphotos.interrupted.offlineautobody = riprende automaticamente se il tuo diario si riconnette prima che questa esecuzione scada; altrimenti puoi rieseguire la scansione della tua esportazione invariata per finire.
linux.window.takeoutphotos.interrupted.offlineautoheading = in pausa · in attesa del tuo diario
linux.window.takeoutphotos.interrupted.offlinemanualheading = in pausa · diario non raggiungibile
linux.window.takeoutphotos.interrupted.offlinemanualinplacebody = non ci si poteva connettere al tuo diario. quando si riconnette, riesegui la scansione della tua esportazione invariata e conferma di nuovo per importare le foto rimanenti.
linux.window.takeoutphotos.interrupted.offlinemanualrechoosebody = non ci si poteva connettere al tuo diario. quando si riconnette, scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione delle foto rimanenti.
linux.window.takeoutphotos.interrupted.restartbodyinplace = { $count ->
    [one] resta 1 foto da importare. riesegui la scansione della tua esportazione invariata e conferma di nuovo per importarla.
    [many] restano { $display } di foto da importare. riesegui la scansione della tua esportazione invariata e conferma di nuovo per importare il resto.
   *[other] restano { $display } foto da importare. riesegui la scansione della tua esportazione invariata e conferma di nuovo per importare il resto.
}
linux.window.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
    [one] resta 1 foto da importare. scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione della foto.
    [many] restano { $display } di foto da importare. scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione del resto.
   *[other] restano { $display } foto da importare. scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione del resto.
}
linux.window.takeoutphotos.interrupted.restartbodyunknown = la tua importazione precedente non è finita. scegli di nuovo la tua esportazione invariata per rieseguire la scansione e confermare l'importazione delle foto rimanenti.
linux.window.takeoutphotos.interrupted.restartheadingcounts = { $count ->
    [one] importazione in pausa a { $doneDisplay } su 1 foto scelta
    [many] importazione in pausa a { $doneDisplay } su { $totalDisplay } di foto scelte
   *[other] importazione in pausa a { $doneDisplay } su { $totalDisplay } foto scelte
}
linux.window.takeoutphotos.interrupted.restartheadingplain = importazione in pausa
linux.window.takeoutphotos.interrupted.scanbody = non è entrato nulla nel tuo diario. la tua esportazione resta dov'è.
linux.window.takeoutphotos.interrupted.scanheading = la scansione non è finita
linux.window.takeoutphotos.issue.cloud.body = per evitare di avviare download, l'app di solstone non apre i segnaposto dei file disponibili solo nel cloud. scarica prima l'intera esportazione in locale, poi sceglila di nuovo.
linux.window.takeoutphotos.issue.cloud.heading = { $count ->
    [one] 1 file non scaricato su questo computer
    [many] { $display } di file non scaricati su questo computer
   *[other] { $display } file non scaricati su questo computer
}
linux.window.takeoutphotos.issue.gap.bodyplural = Google Takeout può mettere una foto in una parte e il file che ne indica la data in un'altra. aggiungi le parti { $missing } prima della scansione, così si possono associare le foto ai file con le rispettive date anche se si trovano in parti diverse.
linux.window.takeoutphotos.issue.gap.bodysingular = Google Takeout può mettere una foto in una parte e il file che ne indica la data in un'altra. aggiungi la parte { $missing } prima della scansione, così si possono associare le foto ai file con le rispettive date anche se si trovano in parti diverse.
linux.window.takeoutphotos.issue.gap.headingplural = mancano le parti { $missing }
linux.window.takeoutphotos.issue.gap.headingsingular = manca la parte { $missing }
linux.window.takeoutphotos.issue.location.body = scegli file o una cartella su un'unità locale, non un collegamento, un alias o una cartella di rete. non è stato copiato nulla.
linux.window.takeoutphotos.issue.location.heading = posizione dell'esportazione non supportata
linux.window.takeoutphotos.issue.mixed.body = scegli parti ZIP o TGZ distinte e numerate da una singola esportazione di Google Takeout.
linux.window.takeoutphotos.issue.mixed.heading = queste parti non possono essere scansionate insieme
linux.window.takeoutphotos.issue.notphotos.body = l'app di solstone non ha trovato un'esportazione di Google Foto in ciò che hai scelto. i tuoi file restano intatti.
linux.window.takeoutphotos.issue.notphotos.bodysuggested = sembra che si tratti di { $kind } e non di Google Foto. usa invece "scegli i file…".
linux.window.takeoutphotos.issue.notphotos.heading = nessuna esportazione di Google Foto trovata qui
linux.window.takeoutphotos.issue.pickerlimit.body = puoi scegliere fino a 128 parti dell'archivio compresso alla volta, quindi questa selezione è stata svuotata, incluse eventuali parti scelte prima. scegli di nuovo tutte le parti in gruppi di massimo 128, usando "aggiungi altre parti…" prima di avviare un'unica scansione. questo limite non significa che ti serva una nuova esportazione, e le importazioni precedenti e qualsiasi importazione in pausa restano intatte.
linux.window.takeoutphotos.issue.pickerlimit.heading = troppe parti dell'archivio compresso scelte in una volta
linux.window.takeoutphotos.issue.unreadable.body = l'app di solstone non ha potuto aprire questa esportazione locale. controlla che i file siano leggibili su un'unità locale e riprova. non è stato copiato nulla.
linux.window.takeoutphotos.issue.unreadable.heading = non è stato possibile leggere ciò che hai scelto
linux.window.takeoutphotos.picker.helper = seleziona tutte le parti ZIP o TGZ di una stessa esportazione, oppure scegli una cartella di Google Takeout decompressa.
linux.window.takeoutphotos.preparing.archives = { $count ->
    [one] 1 parte di archivio compresso selezionata ({ $size })
    [many] { $display } di parti di archivio compresso selezionate ({ $size })
   *[other] { $display } parti di archivio compresso selezionate ({ $size })
}
linux.window.takeoutphotos.preparing.folder = cartella di esportazione decompressa: { $folder }
linux.window.takeoutphotos.preparing.tgznote = le parti TGZ vengono lette dall'inizio alla fine, quindi l'archivio compresso viene letto in locale una volta durante la scansione e una durante l'importazione delle foto scelte.
linux.window.takeoutphotos.preparing.unknowntotal = { $count ->
    [one] la parte { $parts } è selezionata. Google Takeout non indica quante parti compongono un'esportazione, quindi aggiungi le eventuali parti rimanenti prima della scansione.
    [many] le parti { $parts } sono selezionate. Google Takeout non indica quante parti compongono un'esportazione, quindi aggiungi le eventuali parti rimanenti prima della scansione.
   *[other] le parti { $parts } sono selezionate. Google Takeout non indica quante parti compongono un'esportazione, quindi aggiungi le eventuali parti rimanenti prima della scansione.
}
linux.window.takeoutphotos.prescan.disclosure = la tua esportazione resta esattamente dov'è e rimane la tua copia principale. l'app di solstone non copia mai l'intero archivio compresso. vengono importate solo copie di piccole dimensioni delle foto memorabili. leggere in locale un'esportazione di grandi dimensioni può richiedere un po' di tempo.
linux.window.takeoutphotos.recap.leftout = { $count ->
    [one] 1 foto scelta era già stata esclusa nel tuo diario ed è rimasta esclusa.
    [many] { $display } di foto scelte erano già state escluse nel tuo diario e sono rimaste escluse.
   *[other] { $display } foto scelte erano già state escluse nel tuo diario e sono rimaste escluse.
}
linux.window.takeoutphotos.recap.matched = { $count ->
    [one] 1 foto scelta corrispondeva a una foto già nel tuo diario e resta collegata.
    [many] { $display } di foto scelte corrispondevano a foto già nel tuo diario e restano collegate.
   *[other] { $display } foto scelte corrispondevano a foto già nel tuo diario e restano collegate.
}
linux.window.takeoutphotos.recap.none = non è ancora arrivata nessuna nuova foto.
linux.window.takeoutphotos.recap.received = { $count ->
    [one] 1 foto è già arrivata nel tuo diario e resta lì.
    [many] { $display } di foto sono già arrivate nel tuo diario e restano lì.
   *[other] { $display } foto sono già arrivate nel tuo diario e restano lì.
}
linux.window.takeoutphotos.recap.suppressed = { $count ->
    [one] 1 foto scelta era già stata rimossa dal tuo diario ed è rimasta esclusa.
    [many] { $display } di foto scelte erano già state rimosse dal tuo diario e sono rimaste escluse.
   *[other] { $display } foto scelte erano già state rimosse dal tuo diario e sono rimaste escluse.
}
linux.window.takeoutphotos.review.body = la scansione è finita. rivedi nel tuo diario le foto scelte, l'intervallo di date e i dettagli prima che venga importato qualcosa. la tua esportazione resta dov'è.
linux.window.takeoutphotos.review.bodyresuming = la nuova scansione della tua esportazione invariata è finita. conferma nel tuo diario per importare le foto rimanenti. la tua esportazione resta dov'è.
linux.window.takeoutphotos.review.heading = da rivedere nel tuo diario
linux.window.takeoutphotos.review.headingresuming = da confermare nel tuo diario
linux.window.takeoutphotos.scan.localdetail = in locale sono in corso la lettura dei dettagli delle foto e l'associazione delle rispettive date. non è ancora stata importata nessuna foto.
linux.window.takeoutphotos.scan.localheading = scansione in corso della tua esportazione nella sua posizione attuale…
linux.window.takeoutphotos.scan.partcounter = parte { $done } di { $total }
linux.window.takeoutphotos.scan.photoschecked = { $count ->
    [one] 1 foto controllata
    [many] { $display } di foto controllate
   *[other] { $display } foto controllate
}
linux.window.takeoutphotos.scan.photosfound = { $count ->
    [one] 1 foto trovata
    [many] { $display } di foto trovate
   *[other] { $display } foto trovate
}
linux.window.takeoutphotos.scan.selectingdetail = in base a quei dettagli, il tuo diario sta scegliendo quali foto associare alle tue giornate. non è ancora stata importata nessuna foto.
linux.window.takeoutphotos.scan.selectingheading = scelta delle foto memorabili con il tuo diario in corso…
linux.window.takeoutphotos.scan.unreadableskipped = { $count ->
    [one] 1 elemento illeggibile saltato
    [many] { $display } di elementi illeggibili saltati
   *[other] { $display } elementi illeggibili saltati
}
linux.window.takeoutphotos.scan.unsupportedskipped = { $count ->
    [one] 1 foto in un formato non supportato saltata
    [many] { $display } di foto in formati non supportati saltate
   *[other] { $display } foto in formati non supportati saltate
}
linux.window.takeoutphotos.tile.attention = foto di Google Takeout · apri "importazione" per vedere perché
linux.window.takeoutphotos.tile.paused = foto di Google Takeout
linux.window.takeoutphotos.tile.review = rivedi le foto di Google Takeout
linux.window.takeoutphotos.tile.scanning = foto di Google Takeout
linux.window.takeoutphotos.tile.scanningword = scansione in corso
linux.window.takeoutphotos.tile.sending = { $count ->
    [one] { $doneDisplay } su 1 foto di Google Takeout
    [many] { $doneDisplay } su { $totalDisplay } di foto di Google Takeout
   *[other] { $doneDisplay } su { $totalDisplay } foto di Google Takeout
}
linux.window.takeoutphotos.transfer.arrived = { $count ->
    [one] 1 foto è arrivata nel tuo diario.
    [many] { $display } di foto sono arrivate nel tuo diario.
   *[other] { $display } foto sono arrivate nel tuo diario.
}
linux.window.takeoutphotos.transfer.availability = le foto che il tuo diario conserva compaiono nei rispettivi giorni appena il tuo diario le descrive.
linux.window.takeoutphotos.transfer.heading = importazione delle foto scelte in corso…
linux.window.takeoutphotos.transfer.linked = { $count ->
    [one] 1 foto corrispondeva a una foto già nel tuo diario ed è stata collegata senza aggiungere un'altra copia.
    [many] { $display } di foto corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
   *[other] { $display } foto corrispondevano a foto già nel tuo diario e sono state collegate senza aggiungere un'altra copia.
}
linux.window.takeoutphotos.transfer.progressarrived = { $count ->
    [one] { $doneDisplay } su 1 foto arrivata nel tuo diario
    [many] { $doneDisplay } su { $totalDisplay } di foto arrivate nel tuo diario
   *[other] { $doneDisplay } su { $totalDisplay } foto arrivate nel tuo diario
}
linux.window.takeoutphotos.transfer.progressfinished = { $count ->
    [one] operazione completata per { $doneDisplay } su 1 foto scelta
    [many] operazione completata per { $doneDisplay } su { $totalDisplay } di foto scelte
   *[other] operazione completata per { $doneDisplay } su { $totalDisplay } foto scelte
}
linux.window.takeoutphotos.transfer.tgznote = è in corso la lettura in locale delle foto scelte dal tuo archivio compresso TGZ.
linux.window.takeoutphotos.transfer.unreadableskipped = { $count ->
    [one] 1 elemento illeggibile è stato saltato durante la scansione.
    [many] { $display } di elementi illeggibili sono stati saltati durante la scansione.
   *[other] { $display } elementi illeggibili sono stati saltati durante la scansione.
}
linux.window.takeoutphotos.transfer.unsupportedskipped = { $count ->
    [one] 1 foto in un formato non supportato è stata saltata durante la scansione.
    [many] { $display } di foto in formati non supportati sono state saltate durante la scansione.
   *[other] { $display } foto in formati non supportati sono state saltate durante la scansione.
}
linux.window.takeoutphotos.unsupported.body = il tuo diario ha bisogno di un aggiornamento per scegliere le foto in base a una scansione dell'esportazione di Google Takeout nella sua posizione attuale. la tua esportazione resta dov'è e non viene copiata.
linux.window.takeoutphotos.unsupported.heading = aggiorna il tuo diario per importare le foto di Google Takeout
linux.window.takeoutphotos.discovery.kindphotos = possibile esportazione Google Foto
linux.window.takeoutphotos.discovery.kindphotosmixedzip = possibile esportazione Google Foto · ZIP misto
linux.window.takeoutphotos.discovery.kindphotosmixedexport = possibile esportazione Google Foto · esportazione mista
linux.window.takeoutphotos.discovery.reasonphotos = l'elenco ZIP corrisponde a Google Foto.
linux.window.takeoutphotos.discovery.reasonphotosgroup = { $count ->
    [one] l'elenco ZIP corrisponde a Google Foto in 1 parte.
    [many] gli elenchi ZIP corrispondono a Google Foto in { $display } di parti.
   *[other] gli elenchi ZIP corrispondono a Google Foto in { $display } parti.
}
linux.window.takeoutphotos.discovery.guarantee = la scansione avviene dove si trova l'archivio compresso. non viene copiato per intero, arrivano solo le foto memorabili e la tua esportazione resta la copia principale.
linux.window.takeoutphotos.discovery.mixedcaveat = gli altri prodotti Google Takeout in questa esportazione non vengono importati qui. per importare un altro prodotto Google Takeout supportato, richiedi un'esportazione separata senza Google Foto.
linux.window.takeoutphotos.discovery.action.scanphotos = scansiona foto…
linux.window.takeoutphotos.discovery.a11y.scanphotos = rivedi e scansiona le foto da { $name }
linux.import.recent.arrived.plain.a11y = { $name }, arrivato nel tuo diario, { $when }.
linux.import.recent.complete = importazione completata
linux.import.recent.complete.rel = importazione completata · { $when }
linux.import.recent.complete.a11y = { $name }, importazione completata, { $when }. apri nel tuo diario.
linux.import.recent.complete.plain.a11y = { $name }, importazione completata, { $when }.
linux.import.recent.failed = importazione non riuscita
linux.import.recent.failed.rel = importazione non riuscita · { $when }
linux.import.recent.failed.a11y = { $name }, importazione non riuscita, { $when }. apri nel tuo diario.
linux.import.recent.failed.plain.a11y = { $name }, importazione non riuscita, { $when }.

linux.pair.insecurerelay = questo link usa un indirizzo relay senza HTTPS. ottieni un nuovo link di abbinamento dal tuo diario.

linux.pair.abandon = ricominciare l'abbinamento?

linux.pair.abandonbody = se ricominci, questo abbinamento incompleto verrà cancellato in locale. ti servirà un nuovo link dal tuo diario.

linux.pair.alreadypaired = questo computer è già abbinato. il tuo abbinamento attuale non è cambiato.

linux.pair.checking = controllo della connessione in corso…

linux.pair.cleared = l'abbinamento incompleto su questo computer è stato cancellato. ottieni un nuovo link di abbinamento dal tuo diario.

linux.pair.compare = confronta entrambe le immagini, i loro colori e angoli, ed entrambe le parole con la marca nella vista rete del tuo diario.

linux.pair.connected = connesso al tuo diario

linux.pair.details = marca completa

linux.pair.disconnect = disconnetti questo computer

linux.pair.disconnectbody = ciò che è già arrivato nel tuo diario resta lì. da questo computer non arriva più nulla nel tuo diario e ciò che è ancora in attesa va al prossimo diario che abbini. questo computer potrebbe restare nell'elenco del tuo diario finché non lo rimuovi da lì.

linux.pair.disconnectfailed = non è stato possibile completare la disconnessione di questo computer. riavvia l'app di solstone e controlla il tuo abbinamento.

linux.pair.disconnectfirst = questo computer è già abbinato. disconnetti prima questo computer per abbinare un nuovo diario. il tuo abbinamento attuale non è cambiato.

linux.pair.disconnecttitle = disconnettere questo computer?

linux.pair.ended = questo abbinamento è terminato

linux.pair.endedbody = questo dispositivo ha bisogno di un nuovo abbinamento per connettersi al tuo diario.

linux.pair.incompatible = questo computer ha già un abbinamento salvato che non può essere sostituito qui. il tuo abbinamento attuale non è cambiato.

linux.pair.incomplete = la marca richiede i due colori, le due immagini e i due angoli, poi le due parole.

linux.pair.intact = il tuo abbinamento attuale non è cambiato.

linux.pair.interrupted = l'abbinamento si è interrotto prima che tu potessi controllare la marca. apri un nuovo link dal tuo diario.

linux.pair.invalid = questo link di abbinamento non funzionerà. ottienine uno nuovo dal tuo diario.

linux.pair.keep = mantieni questo tentativo

linux.pair.keeppaired = mantieni l'abbinamento

linux.pair.link = usa un nuovo link

linux.pair.local = effettuare l'abbinamento con il diario su questo computer?

linux.pair.localcheck = controlla la marca nella vista rete del tuo diario prima dell'abbinamento.

linux.pair.localfail = non è stato possibile verificare il diario su questo computer. apri il tuo diario con lo stesso account di accesso al computer e riprova.

linux.pair.localmismatch = il diario su questo computer non corrisponde al link di abbinamento. ricomincia dal tuo diario.

linux.pair.mismatch = le marche non corrispondono. ottieni un nuovo link di abbinamento dal tuo diario.

linux.pair.nothingtoclear = non c'è nessun abbinamento incompleto da cancellare.

linux.pair.pending = i tuoi progressi sono su questo dispositivo. riprova per completare l'abbinamento.

linux.pair.restart = ricomincia l'abbinamento

linux.pair.retained = il tuo abbinamento è ancora su questo dispositivo. controlla che il tuo diario sia in esecuzione e riprova.

linux.pair.stopapp = ferma l'app di solstone prima di eseguire questo comando, poi avviala di nuovo.

linux.pair.storage = non è stato possibile leggere o salvare i dettagli dell'abbinamento su questo computer.

linux.pair.terminal = inserisci la marca completa che trovi nella vista rete del tuo diario. ti basta digitare le parole e i numeri in ordine, separati da spazi.

linux.pair.unfinished = l'abbinamento non è confermato

linux.pair.unknown = non è stato possibile verificare la connessione

linux.pair.unreadable = non è stato possibile mostrare la marca del tuo diario. riprova prima dell'abbinamento.
linux.addmore.localclaudecodedesc = ciò che hai scritto in Claude Code, la risposta precedente e l'ultima risposta di ogni sessione
linux.addmore.localcodexdesc = ciò che hai scritto in Codex, la risposta precedente e l'ultima risposta di ogni sessione
linux.agents.automationwarning = usalo solo per le sessioni in cui scrivi di persona. evitalo se qui un altro strumento controlla o incapsula { $agent }, perché l'input automatizzato sembra uguale al tuo.
linux.agents.checking = controllo delle sessioni in corso…
linux.agents.checkingdetail = controllo delle tue sessioni di { $agent } in corso…
linux.agents.choicehelper = con "tieni attivo", la tua cronologia esistente entra nel tuo diario e la fonte resta attiva per le nuove sessioni. con "importa una volta", importi la cronologia esistente una sola volta e la fonte resta disattivata.
linux.agents.claudecodebreath = l'app di solstone prende ciò che hai scritto in Claude Code insieme alla risposta precedente e l'ultima risposta di ogni sessione dopo 30 minuti di inattività. tutto va nel tuo diario. l'output degli strumenti e le sessioni non interattive o SDK restano fuori. i prompt più vecchi delle trascrizioni conservate da Claude Code arrivano senza risposte.
linux.agents.cli.about = gestisci le fonti di sessione Claude Code e Codex
linux.agents.cli.busyline = elaborazione delle sessioni di { $agent } in corso…
linux.agents.cli.helpwarning = usalo solo per le sessioni in cui scrivi di persona. evitalo se qui un altro strumento controlla o incapsula Claude Code o Codex, perché l'input automatizzato sembra uguale al tuo.
linux.agents.cli.nonefound = nessun registro di sessione Claude Code o Codex trovato nei percorsi consueti.
linux.agents.cli.notdetected = nessun registro di sessione di { $agent } trovato nel percorso consueto.
linux.agents.cli.offabout = disattiva una fonte di agente di programmazione
linux.agents.cli.onabout = attiva una fonte di agente di programmazione (include la cronologia esistente)
linux.agents.cli.onceabout = importa la cronologia esistente una sola volta senza attivare la fonte
linux.agents.cli.oncestarted = importazione unica della tua cronologia di { $agent } in corso. { $agent } resta disattivato al termine.
linux.agents.cli.statusabout = mostra le fonti di agenti di programmazione rilevate e il loro stato
linux.agents.cli.statusline = { $agent }: { $state }
linux.agents.cli.turnedoff = { $agent } è disattivato. ciò che è già nel tuo diario resta.
linux.agents.cli.turnedon = { $agent } è attivo, inclusa la tua cronologia esistente.
linux.agents.cli.warning = nota: usalo solo per le sessioni in cui scrivi di persona. evitalo se qui un altro strumento controlla o incapsula { $agent }, perché l'input automatizzato sembra uguale al tuo.
linux.agents.codexbreath = l'app di solstone prende ciò che hai scritto in Codex insieme alla risposta precedente e l'ultima risposta di ogni sessione dopo 30 minuti di inattività. tutto va nel tuo diario. l'output degli strumenti e le sessioni non interattive o SDK restano fuori.
linux.agents.importing = importazione della cronologia in corso…
linux.agents.importingdetail = importazione della tua cronologia di { $agent } in corso…
linux.agents.importonce = importa una volta
linux.agents.keepon = tieni attivo
linux.agents.paused = in pausa mentre l'app di solstone è in pausa.
linux.agents.staysinjournal = ciò che è già nel tuo diario resta se lo disattivi.
linux.agents.trouble = problema con le tue sessioni di { $agent }. controlla che i registri delle sessioni di { $agent } siano leggibili e che il tuo diario sia raggiungibile e aggiornato, poi riprova.
linux.agents.troublesub = non completato
linux.agents.turnoff = disattiva
linux.agents.waiting = { $count ->
    [one] 1 in attesa di sincronizzazione
    [many] { $display } in attesa di sincronizzazione
   *[other] { $display } in attesa di sincronizzazione
}
linux.copy.noticealerts = notifiche su questo computer
linux.copy.noticealertsoff = disattivato. attivalo per ricevere banner del desktop tramite la tua sessione desktop.
linux.copy.noticealertson = attivo. le nuove notifiche compaiono come banner del desktop.
linux.copy.noticeapionly = la cronologia delle notifiche non è ancora pronta nel tuo diario. aggiorna il tuo diario per aprirla qui.
linux.copy.noticedenied = questo computer non può aprire la cronologia delle notifiche.
linux.copy.noticeheadless = le installazioni da riga di comando senza desktop non mostrano banner. apri invece la cronologia delle notifiche nel tuo diario.
linux.copy.noticehistory = cronologia delle notifiche
linux.copy.noticehistorybody = apri le notifiche salvate nel tuo diario.
linux.copy.noticehistoryopen = apri la cronologia delle notifiche
linux.copy.noticelocked = sblocca il tuo diario, poi riprova con la cronologia delle notifiche.
linux.copy.noticeportal = alcuni desktop linux non aprono l'app quando fai clic su un banner. se il clic non fa nulla, apri la cronologia delle notifiche qui.
linux.copy.noticesection = notifiche
linux.copy.noticeunavailable = nessun servizio di notifiche desktop ha risposto in questa sessione. la cronologia delle notifiche funziona comunque qui.
linux.copy.noticeunsupported = il tuo diario non ha ancora una cronologia delle notifiche.
linux.glow.close.a11y = chiudi glow
linux.glow.editor.placeholder.a11y = pensiero scritto
linux.glow.guide.desktop.body = in modalità voce, il microfono è attivo e ciò che condividi va direttamente nel tuo diario. i glow insegnano anche al tuo diario la tua voce.
linux.glow.guide.desktop.cta = ho capito
linux.glow.guide.desktop.title = come funziona glow
linux.glow.guide.footer.desktop = scrivere disattiva il microfono. anche cambiare finestra, ridurre a icona o bloccare lo schermo termina il glow.
linux.glow.guide.motion.pause.a11y = metti in pausa le animazioni
linux.glow.guide.motion.play.a11y = riproduci le animazioni
linux.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W o passa sopra la × in alto a destra
linux.glow.guide.tile.finish.title = concludi
linux.glow.guide.tile.open.caption.linux = Ctrl+G nell'app · area di notifica o impostazioni di glow
linux.glow.guide.tile.open.title = apri un glow
linux.glow.guide.tile.type.caption.desktop = fai clic al centro o inizia a scrivere
linux.glow.guide.tile.type.title = scrivi invece
linux.glow.guide.tile.voice.caption.winlinux = fai clic sul bordo o Ctrl+Shift+M
linux.glow.guide.tile.voice.title = torna alla voce
linux.glow.home.action.hint.desktop = apre uno spazio privato per parlare o scrivere nel tuo diario
linux.glow.menu.item = apri glow
linux.glow.mode.type.a11y = passa alla scrittura
linux.glow.mode.voice.a11y = passa alla voce
linux.glow.name = glow
linux.glow.settings.guide.button = mostra come funziona glow
linux.glow.settings.inputs.heading = ingressi
linux.glow.settings.mic.default = predefinito di sistema
linux.glow.settings.mic.label = microfono
linux.glow.settings.mic.listfailed = non è stato possibile elencare i microfoni
linux.glow.settings.mic.none = nessun microfono trovato
linux.glow.settings.mic.selectedmissing = { $name } non è connesso
linux.glow.settings.savefailed = non è stato possibile salvare le impostazioni di glow. riprova tra un momento.
linux.glow.settings.scene.garden = giardino
linux.glow.settings.scene.heading = scena
linux.glow.settings.scene.stars = stelle
linux.glow.settings.sensitivity.heading = sensibilità della voce
linux.glow.settings.sensitivity.help = quanto intensamente la scena risponde a una voce bassa.
linux.glow.settings.sensitivity.reset = reimposta a 3x
linux.glow.state.miclost = microfono disconnesso · passaggio alla scrittura
linux.glow.state.micmissing = nessun microfono trovato · solo scrittura
linux.glow.state.micselectedmissing = microfono selezionato non connesso · solo scrittura
linux.glow.state.micunavailable = microfono non disponibile · solo scrittura
linux.glow.state.notready = glow non è ancora pronto su questo dispositivo. deve ancora completare la configurazione iniziale dal tuo diario.
linux.glow.state.notready.retry = riprova
linux.glow.state.openfailed = non è stato possibile aprire glow in questo momento. riprova tra un momento.
linux.glow.state.nolock = glow non può aprirsi: impossibile controllare il blocco dello schermo. vedi i dettagli
linux.glow.state.nolock.details = dettagli per l'assistenza:
linux.glow.state.nolock.explain = glow si apre solo quando l'app può capire se lo schermo è bloccato, così può chiudersi quando lo blocchi. su questo computer l'app non è riuscita a capirlo. per aiuto, visita { $url }.
linux.glow.state.nolock.notice = glow non può aprirsi perché l'app non può capire quando lo schermo è bloccato. apri l'app di solstone e scegli glow per i dettagli.
linux.glow.state.savefailed.generic = non è stato possibile salvare un glow su questo dispositivo. riprova tra un momento.
linux.glow.state.savefailed.storagefull = non è stato possibile salvare un glow perché lo spazio di archiviazione è pieno. libera spazio su questo dispositivo e riprova.
linux.glow.state.sendconflict = non è stato possibile aggiungere un glow al tuo diario ed è rimasto su questo dispositivo.
linux.health.synchealthwaiting = stato sincronizzazione: connesso; in attesa di sincronizzazione
linux.health.syncwaiting = sincronizzazione: connesso; in attesa di sincronizzazione
linux.pill.syncinglinger = sincronizzazione in corso
linux.pill.waitingunconfirmed = in attesa di sincronizzazione
linux.screenshots.unreadable = non è possibile leggere { $folder }.
linux.shell.browserroomfull = spazio esaurito per altre pagine del browser al momento.
linux.shell.screenactivityfailed = non è stato possibile salvare l'attività sul desktop.
linux.shell.terminalrestarting = la ricezione dal terminale non ha potuto restare in esecuzione.
linux.shell.terminaltmuxmissing = non è stato possibile trovare { $literal1 }.
linux.shell.terminalwaitinglegacy = solstone per { $literal1 } è ancora installato.
linux.shell.withactivity = con attività
linux.technical.heldnote = non è stato possibile consegnare o completare gli elementi trattenuti su questo computer. l'app riprova da sola con quelli rifiutati. eliminane uno qui solo se non vuoi conservarlo.
linux.technical.removeconfirm = eliminare questo elemento trattenuto da questo computer? non si può annullare.
linux.technical.removefailed = non è stato possibile eliminare quell'elemento in questo momento. riprova tra un momento.
linux.technical.removing = eliminazione in corso…
linux.tile.manage = gestisci in riquadri
linux.tile.moreoptions = altre opzioni
linux.tile.notice.busy = troppi riquadri sono aperti nel tuo diario. chiudine uno che non usi oppure riprova più tardi.
linux.tile.notice.cantopenhere = i riquadri non possono aprirsi su questo computer.
linux.tile.notice.closed = questo riquadro si è chiuso. riaprilo dalla schermata di inizio se è ancora lì.
linux.tile.notice.offline = non è possibile connettersi al tuo diario in questo momento. riconnettiti per aprire questo riquadro.
linux.tile.reload = ricarica
linux.tile.reloadtile = ricarica riquadro
linux.tile.unpin = rimuovi dalla schermata di inizio
linux.tray.connectedwaitingunconfirmed = connesso · in attesa di sincronizzazione
linux.tray.connecting = connessione in corso…
linux.welcome.alert = connetti il tuo diario per riceverne gli avvisi.
linux.welcome.another = usa un altro computer
linux.welcome.begin = iniziamo a ricordare
linux.welcome.confirm = quando confermi, i ricordi in attesa andranno in questo diario.
linux.welcome.connect = connetti il tuo diario
linux.welcome.create = crea il tuo diario
linux.welcome.demodevices = dispositivi
linux.welcome.demonetwork = rete
linux.welcome.demopair = abbina un dispositivo
linux.welcome.existing = ho già un diario
linux.welcome.find = apri il pannello del tuo diario sul computer su cui è in esecuzione o su qualsiasi dispositivo già abbinato. su un telefono, inizia da "altro". nella vista rete, scorri fino a "dispositivi" e scegli "abbina un dispositivo".
linux.welcome.here = su questo dispositivo
linux.welcome.intro = puoi iniziare subito. i tuoi ricordi restano in attesa su questo dispositivo finché non connetti il tuo diario.
linux.welcome.legendbook = nel tuo diario
linux.welcome.legenddevice = su questo dispositivo
linux.welcome.legendplay = riproduci di nuovo l'animazione
linux.welcome.linux = linux
linux.welcome.local = i tuoi ricordi restano in attesa su questo dispositivo finché non connetti il tuo diario.
linux.welcome.mac = mac
linux.welcome.range = connetti prima il tuo diario, così dovrai scegliere una sola volta quanto andare indietro.
linux.welcome.save = questo dispositivo non ha potuto salvare la tua scelta. riprova.
linux.welcome.service = avvia l'app di solstone dalla schermata di inizio per usare un link di abbinamento.
linux.welcome.some = alcuni ricordi sono in attesa su questo dispositivo.
linux.welcome.title = ti diamo il benvenuto in solstone.
linux.welcome.unknown = questo dispositivo non può ancora mostrare il conteggio completo.
linux.welcome.waiting = { $count ->
    [one] { $formatted } ricordo in attesa
    [many] { $formatted } di ricordi in attesa
   *[other] { $formatted } ricordi in attesa
}
linux.welcome.where = mostrami dove
linux.welcome.windows = windows
linux.window.audioactivityonly = nella sezione "schermo", disattiva "solo attività", salva le impostazioni, poi riavvia l'app.
linux.window.audiobreath = l'app di solstone prende l'audio per il tuo diario, anche quando "schermo" è disattivato.
linux.window.audioinputs = microfono e audio del computer
linux.window.audiounavailable = controlla le impostazioni audio, poi disattiva e riattiva l'audio.
linux.window.browserdiscard = scarta le pagine del browser in attesa
linux.window.browserdiscardcommit = scarta le pagine
linux.window.browserdiscardconfirm = le pagine del browser ancora in attesa di entrare nel tuo diario verranno eliminate da questo computer.
linux.window.browserdiscarded = scartate
linux.window.browserdiscardfailed = non è stato possibile finire di scartare. ciò che resta è ancora su questo computer.
linux.window.browserroomfull = lo spazio per le pagine del browser su questo computer è pieno. non arrivano nuove pagine finché quelle in attesa non entrano nel tuo diario o non le scarti.
linux.window.screenactivityfailed = non è stato possibile salvare l'attività sul desktop su questo computer. controlla lo spazio libero, poi scegli riprova.
linux.window.screenloginunavailabledetail = non è possibile controllare quale sessione sia in primo piano. controlla che { $literal1 } sia in esecuzione, poi scegli riprova.
linux.window.screenunreachabledetail = non è possibile connettersi alla tua sessione desktop. scegli riprova, oppure esci e accedi di nuovo.
linux.window.terminalrestarting = la ricezione dal terminale non ha potuto restare in esecuzione. scegli riprova.
linux.window.terminaltmuxmissing = non è stato possibile trovare { $literal1 } su questo computer. installa { $literal1 }, poi scegli riprova.
linux.window.terminalwaitinglegacy = solstone per { $literal1 } è ancora installato. esegui { $literal2 } terminal on in un terminale per spostarlo.
linux.window.whatiswaiting = cosa è in attesa

linux.addmore.needsjournal = serve un diario
linux.screenshots.missinggeneric = la cartella degli screenshot non è più su questo computer.
linux.screenshots.unreadablegeneric = non è stato possibile leggere la cartella degli screenshot.
linux.welcome.back = ‹ indietro
linux.welcome.connectsubmit = connetti
linux.welcome.startingdetail = avvio dell'app di solstone in corso per permetterti di incollare un link di abbinamento.

linux.desktop.anothercopyisalreadyrunning = un'altra copia dell'app di solstone è già in esecuzione (occupa { $busname }), quindi questa non si è avviata. per controllarla, esegui: { $statuscommand }
linux.doctor.warnfirefoxsnaprefusedaskagain = avviso{ $ws1 }firefox (snap){ $ws2 }hai impostato il desktop per non lasciare che firefox avvii l'app di solstone, quindi non viene preso nulla da firefox. per ricevere di nuovo la richiesta, esegui:{ $ws3 }{ $command }
linux.window.startsatlogin = l'app di solstone si avvia quando accedi a questo computer.

linux.cli.cachedays = { $count ->
    [one] su { $count } giorno
    [many] su { $count } di giorni
   *[other] su { $count } giorni
    }

linux.cli.cachesegments = { $count ->
    [one] { $count } segmento
    [many] { $count } di segmenti
   *[other] { $count } segmenti
    }

linux.cli.cachesummary = { $ws1 }{ $segments } { $days }, { $size } MB

linux.cli.incompletesegments = { $count ->
    [one] { $ws1 }{ $count } segmento incompleto
    [many] { $ws1 }{ $count } di segmenti incompleti
   *[other] { $ws1 }{ $count } segmenti incompleti
    }

linux.cli.startatlogin = avvia l'app di solstone all'accesso: on o off

linux.cli.startatloginnotinstalled = l'app di solstone non è ancora configurata per funzionare su questo computer. { $literal1 } la avvia ora e quando effettui l'accesso.

linux.copy.notesprogress = { $count ->
    [one] { $sent } su { $found } nota nel tuo diario
    [many] { $sent } su { $found } di note nel tuo diario
   *[other] { $sent } su { $found } note nel tuo diario
    }

linux.copy.screenshotsprogress = { $count ->
    [one] { $done } su { $total } screenshot nel tuo diario
    [many] { $done } su { $total } di screenshot nel tuo diario
   *[other] { $done } su { $total } screenshot nel tuo diario
    }

linux.copy.thisstartsthesolstoneappnow = questo avvia l'app di solstone ora. solo aprire questa finestra non avvia la ricezione.

linux.doctor.failedcount = { $count ->
    [one] { $count } non riuscito
    [many] { $count } non riusciti
   *[other] { $count } non riusciti
    }

linux.doctor.gstreamerelements = { $count ->
    [one] elemento { $literal1 } { $elements } mancante; installa i pacchetti dei plugin { $literal2 } e good/base
    [many] elementi { $literal1 } { $elements } mancanti; installa i pacchetti dei plugin { $literal2 } e good/base
   *[other] elementi { $literal1 } { $elements } mancanti; installa i pacchetti dei plugin { $literal2 } e good/base
    }

linux.doctor.summary = { $ws1 }doctor: 10 controlli, { $failed }, { $warnings }

linux.doctor.warningcount = { $count ->
    [one] { $count } avviso
    [many] { $count } di avvisi
   *[other] { $count } avvisi
    }

linux.folders.estdays = { $count ->
    [one] { $display } giorno
    [many] { $display } di giorni
   *[other] { $display } giorni
    }

linux.folders.estsegments = { $count ->
    [one] ~{ $display } segmento
    [many] ~{ $display } di segmenti
   *[other] ~{ $display } segmenti
    }

linux.folders.estthoughts = { $count ->
    [one] ~{ $display } ragionamento
    [many] ~{ $display } di ragionamenti
   *[other] ~{ $display } ragionamenti
    }

linux.folders.oncount = { $count ->
    [one] { $count } attiva
    [many] { $count } attive
   *[other] { $count } attive
    }

linux.folders.pageprogresscount = { $count ->
    [one] { $done } su { $total } elemento nel tuo diario
    [many] { $done } su { $total } di elementi nel tuo diario
   *[other] { $done } su { $total } elementi nel tuo diario
    }

linux.folders.pausedcount = { $count ->
    [one] { $count } in pausa
    [many] { $count } in pausa
   *[other] { $count } in pausa
    }

linux.folders.previewcontentcount = { $count ->
    [one] { $display } file con contenuto ({ $size })
    [many] { $display } di file con contenuto ({ $size })
   *[other] { $display } file con contenuto ({ $size })
    }

linux.folders.previewmetacount = { $count ->
    [one] { $display } altro file (solo dettagli)
    [many] altri { $display } di file (solo dettagli)
   *[other] altri { $display } file (solo dettagli)
    }

linux.folders.previewspancount = { $count ->
    [one] { $display } elemento · { $start } – { $end }
    [many] { $display } di elementi · { $start } – { $end }
   *[other] { $display } elementi · { $start } – { $end }
    }

linux.folders.tileprogresscount = { $count ->
    [one] { $folder } · { $display } su { $total } nel tuo diario
    [many] { $folder } · { $display } su { $total } nel tuo diario
   *[other] { $folder } · { $display } su { $total } nel tuo diario
    }

linux.home.allpausedcount = { $count ->
    [one] in pausa ({ $display })
    [many] in pausa ({ $display })
   *[other] in pausa ({ $display })
    }

linux.home.allrunningcount = { $count ->
    [one] in esecuzione in silenzio ({ $display })
    [many] in esecuzione in silenzio ({ $display })
   *[other] in esecuzione in silenzio ({ $display })
    }

linux.home.pausedcount = { $count ->
    [one] { $display } in pausa
    [many] { $display } in pausa
   *[other] { $display } in pausa
    }

linux.home.runningcount = { $count ->
    [one] { $display } in esecuzione in silenzio
    [many] { $display } in esecuzione in silenzio
   *[other] { $display } in esecuzione in silenzio
    }

linux.home.runningpausedpair = { $running }, { $paused }

linux.import.filecount = { $count ->
    [one] { $count } file
    [many] { $count } di file
   *[other] { $count } file
    }

linux.import.progressqueued = { $count ->
    [one] { $sent } su { $total } · { $count } altro in attesa
    [many] { $sent } su { $total } · altri { $count } in attesa
   *[other] { $sent } su { $total } · altri { $count } in attesa
    }

linux.import.readyinjournalcount = { $count ->
    [one] { $count } pronta nel tuo diario
    [many] { $count } pronte nel tuo diario
   *[other] { $count } pronte nel tuo diario
    }

linux.import.reviewcount = { $count ->
    [one] { $count } pronta da rivedere
    [many] { $count } pronte da rivedere
   *[other] { $count } pronte da rivedere
    }

linux.import.waitingcount = { $count ->
    [one] { $count } in attesa
    [many] { $count } in attesa
   *[other] { $count } in attesa
    }

linux.panel.pausedforminutes = { $count ->
    [one] in pausa per { $count } minuto. esegui { $literal1 } resume per riprendere prima.
    [many] in pausa per { $count } di minuti. esegui { $literal1 } resume per riprendere prima.
   *[other] in pausa per { $count } minuti. esegui { $literal1 } resume per riprendere prima.
    }

linux.pill.syncingcount = { $count ->
    [one] { $count } in sincronizzazione
    [many] { $count } in sincronizzazione
   *[other] { $count } in sincronizzazione
    }

linux.pill.waitingcount = { $count ->
    [one] { $count } in attesa
    [many] { $count } in attesa
   *[other] { $count } in attesa
    }

linux.service.loginstartunchanged = non è stato possibile modificare l'avvio all'accesso.

linux.shell.pauseminutesleft = { $count ->
    [one] in pausa, { $count } min rimasto
    [many] in pausa, { $count } min rimasti
   *[other] in pausa, { $count } min rimasti
    }

linux.status.heldoldestdays = { $count ->
    [one] più vecchio { $count } gg
    [many] più vecchio { $count } gg
   *[other] più vecchio { $count } gg
    }

linux.status.heldsegments = { $count ->
    [one] Trattenuto: { $count } segmento non inviato
    [many] Trattenuti: { $count } di segmenti non inviati
   *[other] Trattenuti: { $count } segmenti non inviati
    }

linux.status.heldsummary = { $held }, { $oldest }

linux.terminal.control.oldsegmentsheldcount = { $count ->
    [one] { $ws1 }{ $count } vecchio segmento trattenuto
    [many] { $ws1 }{ $count } di vecchi segmenti trattenuti
   *[other] { $ws1 }{ $count } vecchi segmenti trattenuti
    }

linux.terminal.control.segmentsheldcount = { $count ->
    [one] { $ws1 }{ $count } segmento trattenuto
    [many] { $ws1 }{ $count } di segmenti trattenuti
   *[other] { $ws1 }{ $count } segmenti trattenuti
    }

linux.terminal.control.segmentsunfinishedcount = { $count ->
    [one] { $ws1 }{ $count } segmento non finito in attesa che il terminale torni in esecuzione
    [many] { $ws1 }{ $count } di segmenti non finiti in attesa che il terminale torni in esecuzione
   *[other] { $ws1 }{ $count } segmenti non finiti in attesa che il terminale torni in esecuzione
    }

linux.terminal.control.segmentswaitingcount = { $count ->
    [one] { $ws1 }{ $count } segmento in attesa di caricamento
    [many] { $ws1 }{ $count } di segmenti in attesa di caricamento
   *[other] { $ws1 }{ $count } segmenti in attesa di caricamento
    }

linux.terminal.control.tmuxsegmentscount = { $count ->
    [one] { $ws1 }{ $count } segmento da solstone per { $literal2 } in attesa di caricamento
    [many] { $ws1 }{ $count } di segmenti da solstone per { $literal2 } in attesa di caricamento
   *[other] { $ws1 }{ $count } segmenti da solstone per { $literal2 } in attesa di caricamento
    }

linux.tray.connectedwaitingcount = { $count ->
    [one] connesso · { $count } in attesa
    [many] connesso · { $count } in attesa
   *[other] connesso · { $count } in attesa
    }

linux.tray.offlinewaitingcount = { $count ->
    [one] non in linea · { $count } in attesa
    [many] non in linea · { $count } in attesa
   *[other] non in linea · { $count } in attesa
    }

linux.window.startatlogin = avvia all'accesso

linux.window.wontstartatlogin = l'app di solstone non si avvierà quando accedi a questo computer. finché non è in esecuzione, non prende nulla, terminale incluso.

linux.folders.overlapfact.folder = si sovrappone alla cartella { $name }.

linux.folders.overlapfact.obsidian = si sovrappone al tuo vault di Obsidian ({ $name }).

linux.folders.overlapfact.screenshots = si sovrappone alla cartella degli screenshot ({ $name }).

linux.folders.overlapheading.folder = questa cartella si sovrappone alla cartella { $name }.

linux.folders.overlapheading.obsidian = questa cartella si sovrappone al tuo vault di Obsidian ({ $name }).

linux.folders.overlapheading.screenshots = questa cartella si sovrappone alla cartella degli screenshot ({ $name }).

linux.state.terminalrunning = in esecuzione

linux.terminal.control.couldntusefolder = { $ws1 }non è stato possibile usare { $folder }: qualcosa al suo interno non era leggibile

linux.terminal.control.finishing = completamento

linux.terminal.control.newterminalhistory = { $ws1 }nuova cronologia del terminale da qui, e ciò che è già nel tuo diario resta

linux.terminal.reason.differentjournal = la vecchia app usava un altro diario

linux.terminal.reason.forbidden = il diario non lo ha consentito

linux.terminal.reason.httpstatus = il diario ha restituito un errore

linux.terminal.reason.journaltooold = la versione del diario è troppo vecchia

linux.terminal.reason.journalunreachable = diario non raggiungibile

linux.terminal.reason.nooldpairing = nessun vecchio abbinamento trovato

linux.terminal.reason.operationconflict = due richieste in conflitto

linux.terminal.reason.other = riproverà

linux.terminal.reason.paireddevicenotfound = il vecchio abbinamento non è stato trovato

linux.terminal.reason.protocolunsupported = il diario va aggiornato

linux.terminal.reason.replayforbidden = quella richiesta è già stata usata

linux.terminal.reason.requestinvalid = la richiesta non è stata accettata

linux.terminal.reason.selfreplacement = la vecchia app ha lo stesso abbinamento

linux.terminal.reason.targetconflict = il vecchio abbinamento era già stato sostituito

linux.terminal.reason.twooldpairings = trovato più di un vecchio abbinamento

linux.terminal.state.stoppedbyitself = il componente si è fermato da solo

linux.terminal.takeover.stillrunning = solstone per { $literal1 } è ancora in esecuzione.

linux.terminal.takeover.stillstopping = solstone per { $literal1 } si sta ancora arrestando.

linux.terminal.takeover.wouldnotstop = solstone per { $literal1 } non si è fermato.

linux.copy.markunavailablesecond = non disponibile

linux.window.available = disponibile

linux.service.keepsrunningafterlogout = l'app di solstone continua a essere eseguita dopo che termini la sessione e si avvia con questo computer. per farlo, ha attivato il lingering per il tuo account, quindi anche gli altri servizi in secondo piano restano in esecuzione. per disattivare il lingering: { $literal1 }

linux.service.stopsafterlogout = l'app di solstone si ferma quando termini la sessione su questo computer e dopo un riavvio resta ferma finché non accedi. per lasciarla in esecuzione: { $literal1 }

linux.window.exitfullscreen = esci da schermo intero

linux.technical.delete = elimina

linux.shell.lateafternoon = buon pomeriggio

linux.doctor.label.windows = finestre dell'app

linux.doctor.windows.ok = i controlli per glow, i riquadri e la finestra del diario sono riusciti

linux.doctor.windows.other = doctor non è riuscito a determinare se glow, i riquadri e la finestra del diario possono aprirsi. per aiuto, visita { $url }

linux.doctor.windows.otherjournal = doctor non è riuscito a determinare se la finestra del diario può aprirsi. per aiuto, visita { $url }

linux.doctor.windows.othertiles = doctor non è riuscito a determinare se glow e i riquadri possono aprirsi. per aiuto, visita { $url }

linux.glow.state.cantopenhere = glow non può ancora aprirsi su questo computer. vedi come risolvere

linux.pill.refusedwaitingcount = { $count ->
    [one] abbina di nuovo · { $count } in attesa
    [many] abbina di nuovo · { $count } in attesa
   *[other] abbina di nuovo · { $count } in attesa
}

linux.service.loginstartunchangeddetail = non è stato possibile modificare l'avvio all'accesso: { $error }. controlla con { $literal1 } oppure visita { $literal2 }.

linux.terminal.control.couldntusefoldererror = { $ws1 }non è stato possibile usare { $folder }: { $error } (dettagli in { $record }; aiuto: { $literal1 })

linux.terminal.reason.httpstatuscode = il diario ha restituito l'errore { $code }

linux.terminal.reason.unknowncode = motivo sconosciuto ({ $code })

linux.welcome.saveretrying = questo dispositivo non ha ancora potuto salvare la tua scelta. finché l'app di solstone è in esecuzione, la scelta resta valida e l'app continua a provare a salvarla.

linux.window.keptpartial = { $size } (parziale)

linux.windows.blocked = l'app non è riuscita ad avviare la sandbox che tiene separati i contenuti web dal resto dell'app. nell'app di solstone, apri "il tuo diario" e scegli "controlla lo stato" per le opzioni.

linux.windows.cantopen = la finestra del diario, glow e i riquadri non possono aprirsi in questo momento.

linux.windows.fix = per risolvere, esegui questo in un terminale:

linux.windows.glowandtiles = glow e i riquadri non possono aprirsi in questo momento.

linux.windows.journalonly = il tuo diario non può aprirsi nella propria finestra in questo momento.

linux.windows.missing = componenti mancanti su questo computer: { $names }

linux.windows.notice = glow e i riquadri non possono aprirsi in questo momento. apri "il tuo diario" nell'app di solstone o esegui { $command } in un terminale per i dettagli.

linux.windows.unknownpackage = per risolvere, usa il tuo gestore di pacchetti per installare i pacchetti che contengono ciò che manca.

linux.cli.autofailed = l'app non è riuscita a confermare le impostazioni degli aggiornamenti automatici. accedi al desktop ed esegui solstone-linux update --automatic status. per aiuto, visita support.solstone.app.

linux.cli.autoinactive = gli aggiornamenti automatici sono attivi, ma il controllo giornaliero non è pianificato. per configurarlo di nuovo, esegui solstone-linux update --automatic on in un terminale.

linux.cli.automatic = controlla o modifica gli aggiornamenti automatici quando è installata solo l'app

linux.cli.autooff = gli aggiornamenti automatici sono disattivati. per attivarli, esegui solstone-linux update --automatic on in un terminale.

linux.cli.autoon = gli aggiornamenti automatici sono attivi. l'app controlla una volta al giorno. per disattivarli, esegui solstone-linux update --automatic off in un terminale.

linux.cli.autopaused = gli aggiornamenti automatici sono in pausa dopo due tentativi non riusciti. per riprendere i controlli giornalieri, esegui solstone-linux update --automatic on in un terminale.

linux.cli.autounavailable = questo comando funziona quando il programma di installazione di solstone ha configurato solo l'app nella tua cartella home. se ha configurato anche il tuo diario, esegui solstone update --automatic status.

linux.windows.approve = richiedi approvazione

linux.windows.cancelled = la configurazione è stata annullata. puoi riprovare qui più tardi.

linux.windows.checking = controllo delle finestre in corso…

linux.windows.damaged = l'app non è riuscita a verificare i file di configurazione. aggiorna l'app di solstone e riprova. per aiuto, visita support.solstone.app.

linux.windows.failed = l'app non è riuscita a completare la configurazione. scegli "controlla lo stato" per riprovare. per aiuto, visita support.solstone.app.

linux.windows.incomplete = la configurazione non è terminata per il tuo account linux. scegli "controlla lo stato" per riprovare.

linux.windows.inlineall = la finestra del diario, glow e i riquadri non possono aprirsi in questo momento.

linux.windows.inlinejournal = il tuo diario non può aprirsi nella propria finestra in questo momento.

linux.windows.missingtools = a questo computer manca qualcosa che serve all'app per la configurazione. chiedi aiuto a un amministratore. per i dettagli, visita support.solstone.app.

linux.windows.newer = questo computer ha una versione più recente del servizio delle finestre. aggiorna l'app di solstone, poi scegli "controlla lo stato".

linux.windows.noadmin = linux non è riuscito a ottenere l'approvazione. chiedi aiuto a un amministratore, poi riprova qui.

linux.windows.offer = questo computer ha bisogno del permesso per tenere separati i contenuti web dal resto dell'app. puoi continuare a usare l'app e aprire il tuo diario nel browser.

linux.windows.options = configura le finestre

linux.windows.pending = in attesa che linux completi la configurazione…

linux.windows.permission = un amministratore può consentire all'app di avviare queste finestre in sicurezza per il tuo account linux. linux chiederà l'approvazione per eseguire dpkg. installa un servizio di sistema che controlla i file firmati dell'app quando una finestra ne ha bisogno.

linux.windows.ready = le finestre hanno superato i controlli. scegli "apri il tuo diario" oppure riprova glow o il tuo riquadro.

linux.windows.remove = un amministratore può rimuovere solstone-window-service. questo chiude le finestre che lo usano per tutte le persone su questo computer.

linux.windows.servicefailed = il servizio che avvia queste finestre non ha superato il controllo. scegli "controlla lo stato" per riprovare. per aiuto, visita support.solstone.app.

linux.windows.unavailable = l'app non può configurare queste finestre su questo computer in questo momento. puoi comunque usare il tuo diario nel browser. per aiuto, visita support.solstone.app.

linux.windows.updates = l'app resta nella tua cartella home. gli aggiornamenti ordinari non lo chiederanno più.

linux.windows.waiting = controllo di ciò che serve a queste finestre in corso…

linux.folders.software.confirmaction = importali

linux.folders.software.confirmbody = tutto ciò che contengono e che corrisponde ai tipi e all'intervallo che hai scelto andrà nel tuo diario. possono essere migliaia di file e resteranno lì se in seguito disattivi questa opzione.

linux.folders.software.confirmtitle = importare i pacchetti software?

linux.folders.software.heading = pacchetti software

linux.folders.software.leftout = pacchetti software esclusi

linux.folders.software.offnote = toolkit, librerie di codice e output di compilazione di solito non sono un tuo lavoro, quindi restano esclusi a meno che tu non attivi questa opzione.

linux.folders.software.onnote = arrivano anche toolkit, librerie di codice e output di compilazione, ma solo ciò che corrisponde ai tipi e all'intervallo che hai scelto.

linux.folders.software.showall = mostra tutti ({ $count })

linux.folders.software.staysnote = quello che è già nel tuo diario resta.

linux.folders.software.toggle = importa pacchetti software

linux.home.screenlockunseen = l'app non sa quando lo schermo è bloccato, quindi bloccarlo non fermerà la ricezione dello schermo, dell'attività sul desktop o del browser.

linux.local.home = dai una casa ai tuoi ricordi

linux.local.homeconnected = il tuo diario è connesso

linux.local.homefilling = i tuoi ricordi stanno entrando

linux.local.homeinvite = attiva una fonte quando vuoi. ciò che arriva resta in attesa su questo dispositivo finché non connetti il tuo diario.

linux.local.homeleft = { $count ->
        [one] { $formatted } deve ancora entrare
        [many] { $formatted } devono ancora entrare
       *[other] { $formatted } devono ancora entrare
    }

linux.local.homewaiting = { $count ->
        [one] { $formatted } ricordo è in attesa del tuo diario
        [many] { $formatted } di ricordi sono in attesa del tuo diario
       *[other] { $formatted } ricordi sono in attesa del tuo diario
    }

linux.local.homewaitingline = una volta connesso il tuo diario, ciò che è in attesa entra.

linux.window.takeoutphotos.setupabove = connetti il tuo diario in "trova esportazioni" qui sopra per scansionare le foto di Google Takeout.

linux.window.terminalbreath = l'app di solstone prende solo le tue sessioni { $literal1 } su questo computer, incluse quelle che usi tramite { $literal2 }. tutto ciò che prende da queste sessioni va nel tuo diario.

linux.window.nothingwaitingtosync = niente in attesa di sincronizzazione
