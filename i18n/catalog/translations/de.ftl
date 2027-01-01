linux.about.ageday = { $count ->
    [one] vor { $formatted } Tag
   *[other] vor { $formatted } Tagen
}

linux.about.agehour = { $count ->
    [one] vor { $formatted } Stunde
   *[other] vor { $formatted } Stunden
}

linux.about.ageminute = { $count ->
    [one] vor { $formatted } Minute
   *[other] vor { $formatted } Minuten
}

linux.about.app = Linux-Desktop-App

linux.about.block = { $app }{ $break }{ $journal }

linux.about.journal = Journal

linux.about.lastseen = { $journal } · zuletzt gesehen { $age }

linux.about.now = soeben

linux.about.unknown = Journalversion unbekannt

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

linux.addmore.browseall = alle Importer in deinem Journal durchsuchen

linux.addmore.browsealldesc = Journale, Blogs, KI-Chats, Notizen und Körper

linux.addmore.checkingstatusnote = Status wird geprüft…

linux.addmore.choosefiles = Dateien auf diesem Computer wählen

linux.addmore.choosefilesdesc = PDFs, Audio, Bilder oder ein App-Export

linux.addmore.devicesunavailable = welche deiner anderen Geräte diese Quellen nutzen, konnte gerade nicht geladen werden.

linux.addmore.empty = keine Treffer für "{ $query }".

linux.addmore.guide = Anleitung

linux.addmore.includesfamily = umfasst { $member }

linux.addmore.loadingnote = dein Journal wird geprüft…

linux.addmore.localbrowsersdesc = Seiten auf Websites, die du in deinen Browsern erlaubst

linux.addmore.localfoldersdesc = Notizen, Dokumente und Bilder aus ausgewählten Ordnern

linux.addmore.localobsidiandesc = Markdown-Notizen aus einem lokalen Vault

linux.addmore.localscreendesc = dein Bildschirm und deine Desktop-Aktivität

linux.addmore.localscreenshotsdesc = Bildschirmfotos, die auf diesem Computer gespeichert sind

linux.addmore.localterminaldesc = tmux-Sitzungen auf diesem Computer

linux.addmore.offlinenote = dein Journal war gerade nicht erreichbar. Quellen auf diesem Computer und Dateiimporte funktionieren weiterhin.

linux.addmore.openfailed = dein Journal konnte gerade nicht geöffnet werden. versuch es noch einmal.

linux.addmore.openimports = Importe im Journal öffnen

linux.addmore.opensources = Quellen im Journal öffnen

linux.addmore.refusednote = dein Journal akzeptiert diesen Computer nicht mehr. kopple ihn erneut, um Quellen zu sehen, die sich mit deinem Journal verbinden, sowie App-Importer und Quellen für deine anderen Geräte.

linux.addmore.searcharia = Quellen, Apps und Importe suchen

linux.addmore.searchplaceholder = Quellen, Apps oder Exporte suchen

linux.addmore.sectionimports = Dateien importieren oder aus einer anderen App

linux.addmore.sectionlocal = auf diesem Computer

linux.addmore.sectionlocalactive = bereits aktiv

linux.addmore.sectionotherdevices = auf deinen anderen Geräten verfügbar

linux.addmore.sectionsyncs = mit deinem Journal verbinden

linux.addmore.servicedownnote = die solstone-App läuft nicht oder antwortet gerade nicht.

linux.addmore.setup = einrichten

linux.addmore.unpairednote = verbinde ein Journal, um Quellen zu sehen, die sich damit verbinden, sowie App-Importer und Quellen für deine anderen Geräte.

linux.addmore.unsupportednote = aktualisiere dein Journal, um hier Journal-Quellen und Importer zu durchsuchen.

linux.addmore.usedon = genutzt auf { $devices }

linux.bin.solstoneterminal.couldnotinstallsiginthandler = der { $literal1 }-Handler konnte nicht installiert werden: { $err }

linux.bin.solstoneterminal.couldnotinstallsigtermhandler = der { $literal1 }-Handler konnte nicht installiert werden: { $err }

linux.bin.solstoneterminal.executablemustbeabsolute = { $value1 }: Pfad zur Programmdatei muss absolut sein

linux.bin.solstoneterminal.nothinghere = { $value1 }: hier ist nichts

linux.bin.solstoneterminal.stillrunning = { $value1 }: läuft noch

linux.browser.status.browserconnected = Browser verbunden: { $value1 }

linux.browser.status.browserpagesthiscomputerwaiting = { $ws1 }Browserseiten auf diesem Computer warten auf die Übertragung in dein Journal: { $value1 }

linux.browser.status.chromeedge = Chrome oder Edge

linux.browser.status.ifyouhaventyet = { $ws1 }falls noch nicht, füge die solstone-Erweiterung zu { $served } hinzu: { $url }

linux.browser.status.n0kb = { $value1 } KB

linux.browser.status.n1mb = { $value1 } MB

linux.cli.agreewithoutbeingasked = zustimmen, ohne gefragt zu werden

linux.cli.anothercopyofthesolstoneappisalreadyrunning = In dieser Anmeldesitzung läuft bereits eine andere Instanz der solstone-App, daher wurde diese hier nicht gestartet. Beende die andere Instanz und versuch es erneut.

linux.cli.browserendpointisnottrusted = Browser-Endpoint ist nicht vertrauenswürdig

linux.cli.cachex = Zwischenspeicher:{ $ws1 }{ $value1 }

linux.cli.cachexnotcreatedyet = Zwischenspeicher:{ $ws1 }{ $value1 } (noch nicht angelegt)

linux.cli.commandoutputexceededitsbound = die Befehlsausgabe hat ihre Grenze überschritten

linux.cli.commandtimedout = Zeitüberschreitung beim Befehl

linux.cli.configupdateerrorx = Fehler bei der Konfigurationsaktualisierung: { $error }

linux.cli.configx = Konfiguration: { $value1 }

linux.cli.confirmyourjournalsmarkexitcodes0pairedand = bestätige die mark deines Journals.{ $ws1 }Exit-Codes:{ $ws2 }0{ $ws3 }gekoppelt und bestätigt oder schon bestätigt{ $ws4 }1{ $ws5 }nicht gekoppelt, nichts geändert oder kein Terminal{ $ws6 }2{ $ws7 }Nutzungsfehler{ $ws8 }5{ $ws9 }zurückgehalten

linux.cli.couldnotdiscardthebrowserpagesx = die Browserseiten konnten nicht verworfen werden: { $error }

linux.cli.couldnotstartx = konnte nicht starten: { $error }

linux.cli.couldntkeepthatlinkforthe = dieser Link konnte nicht für das Fenster gespeichert werden: { $error }

linux.cli.credentialabsent = Zugangsdaten fehlen

linux.cli.discardfailed = Verwerfen ist nicht gelungen

linux.cli.discardreplytoolarge = Antwort aufs Verwerfen ist zu groß

linux.cli.discardwaitingbrowserpages = wartende Browserseiten verwerfen

linux.cli.drawcursor = Cursor zeichnen

linux.cli.editsettings = Einstellungen bearbeiten

linux.cli.enterapositiveinteger = Gib eine positive ganze Zahl ein.

linux.cli.enteryorn = Gib { $literal1 } oder { $literal2 } ein.

linux.cli.erroreditingsettingsx = Fehler beim Bearbeiten der Einstellungen: { $error }

linux.cli.errorx = Fehler: { $error }

linux.cli.howmanyminutestopausefordefaultuntilyouresu = Wie viele Minuten pausieren? (Standard: bis zum Fortsetzen)

linux.cli.installgnomeandkwinactivityhelperassets = { $command1 }- und { $command2 }-Helfer für Aktivität installieren

linux.cli.installsystemduserservice = systemd-Benutzerdienst installieren

linux.cli.invaliddiscardreply = ungültige Antwort aufs Verwerfen

linux.cli.journalversionx = Journalversion: { $version-str }

linux.cli.linkedprivatestateisalreadyinuse = Verknüpfter privater Zustand ist schon in Verwendung

linux.cli.missingexecutabledirectory = Verzeichnis der Programmdatei fehlt

linux.cli.moveexistingsolstonetmuxinto = ein vorhandenes solstone für { $command0 } in diese App verschieben

linux.cli.nosessionbussothereisnodesktoptosetupx = kein Session-Bus, kein Desktop zum Einrichten: { $error }

linux.cli.notset = (nicht gesetzt)

linux.cli.pairthisdevicewithyourjournal = dieses Gerät mit deinem Journal koppeln

linux.cli.pairthisdevicewithyourjournalexitcodes0pair = dieses Gerät mit deinem Journal koppeln.{ $ws1 }Exit-Codes:{ $ws2 }0{ $ws3 }gekoppelt und bestätigt oder schon bestätigt{ $ws4 }1{ $ws5 }nicht gekoppelt, nichts geändert oder kein Terminal{ $ws6 }2{ $ws7 }Nutzungsfehler{ $ws8 }5{ $ws9 }zurückgehalten

linux.cli.pauseintake = Annahme pausieren

linux.cli.resumeintake = Annahme fortsetzen

linux.cli.screenaudiodesktopactivityoff = Bildschirm, Audio und Desktop-Aktivität: on oder off

linux.cli.segmentdurationinsecondsdefault300 = Segmentdauer in Sekunden (Standard: 300)

linux.cli.segmentintervalseconds = Segmentintervall in Sekunden

linux.cli.servicex = { $ws1 }Dienst: { $value1 }

linux.cli.settingsboolprompt = { $label } [{ $answer }]:{ $ws1 }

linux.cli.settingsintprompt = { $label } [{ $current }]:{ $ws1 }

linux.cli.settingssavedtox = { $ws1 }Einstellungen gespeichert unter { $value1 }

linux.cli.setupappalreadyrunning = die Ersteinrichtung konnte nicht starten, weil die solstone-App läuft. beende die solstone-App zuerst und versuch es noch einmal. es wurde keine Eingabe verarbeitet. App-Zustand, Konfiguration und privater Zustand sind unverändert.

linux.cli.setupconfigfailed = die Ersteinrichtung ist vor der Kopplung fehlgeschlagen, weil die solstone-App ihre Konfiguration nicht sicher aktualisieren konnte.

linux.cli.setupconnectionfailed = Ersteinrichtung fehlgeschlagen: die solstone-App konnte sich nicht mit deinem Journal verbinden.

linux.cli.setupfailedx = Ersteinrichtung fehlgeschlagen: { $error }

linux.cli.setupthegnomepaneliconwherepauseandresumel = { $command1 }-Panel-Symbol einrichten, über das du pausieren und fortsetzen kannst

linux.cli.showstatus = Status anzeigen

linux.cli.showwhetherterminaliswhat = zeige, ob das Terminal an ist und was es tut

linux.cli.showyourappandjournalversions = zeige die Versionen deiner App und des Journals

linux.cli.startpaused = Pausiert starten

linux.cli.startupcouldnotcontinuebecausethesolstoneapp = Der Start konnte nicht weitergehen, weil die solstone-App den Abgleichstatus vom letzten Start nicht löschen konnte. Prüfe, ob sie ihre lokalen Daten schreiben kann, und versuch es erneut.

linux.cli.startupcouldnotcontinuebecausethesolstoneapp2 = Der Start konnte nicht weitergehen, weil die solstone-App ihre lokalen Daten nicht sicher vorbereiten konnte. Sieh nach, dass die solstone-App ihre lokalen Daten schreiben kann, und versuch es noch einmal.

linux.cli.streamnamedefaultstohostnamederived = Name des Datenstroms (Standard: vom Hostnamen abgeleitet)

linux.cli.streamx = Datenstrom: { $stream }

linux.cli.terminaloffstatus = Terminal: { $command3 } oder status

linux.cli.thesetakeeffectthenexttimethesolstoneappsta = Das gilt beim nächsten Start der solstone-App.

linux.cli.thesolstoneappforlinuxtakesinwhatyousharew = die solstone-App für Linux nimmt entgegen, was du mit ihr teilst, und alles davon geht in dein Journal. Teil von solstone.

linux.cli.turnterminal = Terminal einschalten

linux.cli.turnterminaloff = Terminal ausschalten

linux.cli.uninstallsystemduserservice = systemd-Benutzerdienst deinstallieren

linux.cli.verifyinstallprerequisites = Installationsvoraussetzungen überprüfen

linux.cli.windowscopeexitedx = Fenster-Scope beendet: { $status }

linux.clipboard.agentinstructions = solstone-App für Linux (Repository: { $repo })
    Quelle: { $repository }
    Lies INSTALL.md unter { $install } für Einrichtung und Aufbau.
    Konfiguration: { $config_path }
    Segmente: { $captures_dir }
    Protokolle: { $logs }
    Dienst: { $service }

linux.control.screenandaudioneedyourdesktopsession = Bildschirm und Audio brauchen eine Desktop-Sitzung. es läuft keine.

linux.control.solstonefortmuxhadbeenstoppedso = { $ws1 }solstone für { $literal2 } war beendet, deshalb bleibt das Terminal aus

linux.control.terminalhistorycontinued = { $ws1 }Terminalverlauf: fortgesetzt

linux.control.terminalhistorycontinuedundertheoldpairing = { $ws1 }Terminalverlauf: fortgesetzt, unter der alten Kopplung

linux.control.thesolstoneappdidnotanswerin = die solstone-App hat nicht rechtzeitig geantwortet. versuch es in einem Moment noch einmal.

linux.control.thesolstoneappisntrunning = { $ws1 }die solstone-App läuft nicht

linux.control.thesolstoneappisntrunningstart = die solstone-App läuft nicht. starte sie und versuch es noch einmal.

linux.control.thesolstoneappisstartingtryagain = die solstone-App startet. versuch es in einem Moment noch einmal

linux.control.thisneedsattentionpleasecontactsupport = { $ws1 }das braucht Aufmerksamkeit: bitte wende dich an den Support

linux.copy.aboutheading = über solstone

linux.copy.aboutmadeby = von { $literal1 }.

linux.copy.activityonly = nur Aktivität

linux.copy.activityroute = Route für Aktivität

linux.copy.anythingwaitingsyncstaysthis = alles, was auf den Abgleich wartet, bleibt auf diesem Computer. um zu sehen, was zu tun ist, führe aus: { $literal1 }

linux.copy.anythingwaitingtosyncstaysonthiscomputerthe = alles, was auf den Abgleich wartet, bleibt auf diesem Computer. die solstone-App versucht es noch einmal, wenn dein Journal erreichbar ist.

linux.copy.appsleftoutofdesktopactivity = von der Desktop-Aktivität ausgeschlossene Apps

linux.copy.appversion = App-Version

linux.copy.attentioncount = { $count ->
    [one] { $formatted } braucht Aufmerksamkeit
   *[other] { $formatted } brauchen Aufmerksamkeit
}

linux.copy.audio = Audio

linux.copy.audiointakecancontinue = die Audio-Annahme kann weitergehen.

linux.copy.availablelogsareshownbelowcheckthenotesforg = verfügbare Protokolle stehen unten. prüfe die Notizen auf Lücken, bevor du eine Kopie speicherst.

linux.copy.cancelpairing = Kopplung abbrechen

linux.copy.checkingstatus = Status wird geprüft…

linux.copy.checkstatus = Status prüfen

linux.copy.choose = wählen

linux.copy.choosefolder = Ordner wählen

linux.copy.choosefolder.v4cba918b = Ordner wählen…

linux.copy.chooseobsidianvault = wähle deinen { $literal1 }-Vault

linux.copy.configfile = Konfigurationsdatei

linux.copy.confirming = wird bestätigt…

linux.copy.confirmyourjournalsmark = die mark deines Journals bestätigen

linux.copy.connected = verbunden mit

linux.copy.connecting = wird verbunden…

linux.copy.connectjournal = mit deinem Journal verbinden

linux.copy.copysaved = Kopie gespeichert.

linux.copy.couldntcheckwhetherallyoursettingsweresaved = ob alle deine Einstellungen gespeichert wurden, war nicht zu prüfen. lies sie erneut, bevor du es noch einmal versuchst.

linux.copy.couldntcheckwhetherintakepausedcheckstatusbe = ob die Annahme pausiert wurde, ließ sich nicht prüfen. prüfe den Status, bevor du es erneut versuchst.

linux.copy.couldntcheckwhetherintakeresumedcheckstatusb = ob die Annahme fortgesetzt wurde, war nicht zu prüfen. prüfe den Status, bevor du es noch einmal versuchst.

linux.copy.couldntcheckwhetherpairingfinishedcheckstatus = ob die Kopplung abgeschlossen wurde, ließ sich nicht prüfen. prüfe den Status, bevor du es erneut versuchst.

linux.copy.couldntopenthatlinkvisitsupportsolstoneappo = dieser Link konnte nicht geöffnet werden. besuche { $literal1 } oder schreib an { $literal2 }.

linux.copy.couldntopenthesolstonewindow = das solstone-Fenster konnte nicht geöffnet werden

linux.copy.couldntopenthesolstonewindowopenxfordetails = das solstone-Fenster konnte nicht geöffnet werden. öffne { $path } für Details.

linux.copy.couldntopenyourbrowsertryagainoropenyourjo = dein Browser konnte nicht geöffnet werden. versuch es noch einmal, oder öffne dein Journal über seine übliche Adresse.

linux.copy.couldntpauseintaketryagain = die Annahme konnte nicht pausiert werden. versuch es noch einmal.

linux.copy.couldntreadthelogfilestryagain = die Protokolldateien konnten nicht gelesen werden. versuch es noch einmal.

linux.copy.couldntreadthelogstryagain = die Protokolle konnten nicht gelesen werden. versuch es noch einmal.

linux.copy.couldntreadthesolstoneappsstatuscheckwhethe = der Status der solstone-App konnte nicht gelesen werden. prüfe, ob sie läuft, und versuch es noch einmal.

linux.copy.couldntreadyoursettingstryagainbeforemaking = deine Einstellungen konnten nicht gelesen werden. versuch es noch einmal, bevor du etwas änderst.

linux.copy.couldntrestartthesolstoneappcheckthedetails = die solstone-App konnte nicht neu gestartet werden. prüfe die Details und versuch es noch einmal.

linux.copy.couldntresumeintaketryagain = die Annahme konnte nicht fortgesetzt werden. versuch es noch einmal.

linux.copy.couldntsaveactivityintaketryagain = die Annahme der Bildschirmaktivität konnte nicht gespeichert werden. versuch es noch einmal.

linux.copy.couldntsaveallyoursettingsyoureditsarestill = nicht alle deine Einstellungen konnten gespeichert werden. deine Änderungen sind noch hier. versuch es noch einmal.

linux.copy.couldntsavethecopytrysavingtoanotherfolder = die Kopie konnte nicht gespeichert werden. versuch, sie in einem anderen Ordner zu speichern.

linux.copy.couldntsaveyouranswertryagain = deine Antwort konnte nicht gespeichert werden. versuch es noch einmal.

linux.copy.couldntsaveyoursettingscheckthedetailsthent = deine Einstellungen konnten nicht gespeichert werden. prüfe die Details und versuch es noch einmal.

linux.copy.couldntstartthesolstoneappcheckthedetailsth = die solstone-App konnte nicht gestartet werden. prüfe die Details und versuch es noch einmal.

linux.copy.couldntverify = Überprüfung nicht möglich

linux.copy.couldntverifyjournalso = dein Journal konnte nicht überprüft werden, deshalb ist nichts verbunden. versuch es noch einmal, oder füge einen Kopplungslink ein.

linux.copy.couldntworkoutthismarksotheresnothingtoco = diese mark war nicht zu erkennen, deshalb gibt es nichts zum Vergleichen. deine aktuelle Kopplung bleibt in Verwendung.

linux.copy.couldntworkoutyourjournalsmarksotheresnot = die mark dieses Journals war nicht zu erkennen, deshalb gibt es nichts zum Vergleichen. hol einen neuen Kopplungslink aus deinem Journal und versuch es noch einmal.

linux.copy.countwaitingsync = wartet auf den Abgleich: { $count }

linux.copy.d1 = solange das an ist, nimmt die solstone-App die Bildschirmfotos entgegen, die du auf diesem Computer machst, und dein Journal behält jedes mit der Minute, in der du es gemacht hast.

linux.copy.d10 = manche Werkzeuge speichern Bildschirmfotos nur auf Anforderung. was nicht gespeichert ist, wird nicht entgegengenommen.

linux.copy.d15 = mehr dazu

linux.copy.d8 = auf diesem Computer konnte kein Ordner Screenshots gefunden werden. wähle den Ordner, in dem deine Bildschirmfotos gespeichert werden.

linux.copy.d8pickertitle = den Ordner wählen, in dem deine Bildschirmfotos gespeichert werden

linux.copy.desktopactivity = Desktop-Aktivität

linux.copy.desktopactivityisonwheneverthesolstoneapptak = Desktop-Aktivität ist an, solange die solstone-App deine Bildschirminhalte entgegennimmt. wenn du pausierst, pausiert beides. die solstone-App nimmt die verwendete App, den Fenstertitel, Webadressen sowie aktive Zeit und Leerlaufzeit entgegen, die du mit ihr teilst. alles geht in dein Journal.

linux.copy.doesthismatchyourjournal = stimmt das mit deinem Journal überein?

linux.copy.drawcursor = Cursor zeichnen

linux.copy.enterawholenumbergreaterthan0 = gib eine ganze Zahl größer als 0 ein.

linux.copy.foundjournalthiscomputer = dein Journal auf diesem Computer gefunden

linux.copy.from = aus { $folder }

linux.copy.getafreshlink = neuen Link holen

linux.copy.gethelp = Hilfe holen

linux.copy.healthdetails = Details zum Zustand

linux.copy.heldinvitechecking = wird geprüft…

linux.copy.heldinvitediscard = Einladung verwerfen

linux.copy.heldinviteneedsupdatebody = diese Einladung braucht eine neuere Version deines Journals, die Teilen unterstützt. die Einladung bleibt auf diesem Gerät gespeichert, damit sie nicht erneut gesendet werden muss. sobald dein Journal aktualisiert ist, versuch es noch einmal.

linux.copy.heldinviteneedsupdatetitle = dein Journal kann diese Einladung noch nicht öffnen

linux.copy.heldinvitenotreadybody = dein Journal wird gerade noch eingerichtet oder wiederhergestellt. die Einladung bleibt auf diesem Gerät gespeichert, damit sie nicht erneut gesendet werden muss. schließ das in deinem Journal ab und versuch es dann noch einmal.

linux.copy.heldinvitenotreadytitle = dein Journal ist noch nicht bereit

linux.copy.heldinvitestillneedsupdate = gerade eben geprüft. dein Journal kann diese Einladung immer noch nicht öffnen.

linux.copy.heldinvitestillnotready = gerade eben geprüft. dein Journal wird immer noch eingerichtet oder wiederhergestellt.

linux.copy.heldinviteunreachable = dein Journal konnte gerade nicht geprüft werden. die Einladung bleibt auf diesem Gerät gespeichert. versuch es in einem Moment noch einmal.

linux.copy.help = Hilfe

linux.copy.helpreport = Problem melden

linux.copy.intake = Annahme

linux.copy.intakeisntrunning = die Annahme läuft nicht.

linux.copy.intakeispauseduntilyouresume = die Annahme ist pausiert, bis du sie fortsetzt.

linux.copy.intakeisrunning = die Annahme läuft.

linux.copy.journal = Journal

linux.copy.journal3 = dein Journal

linux.copy.journaldetails = Details zum Journal

linux.copy.journallinkinvalidbody = kopiere den vollständigen Link aus deinem Chat und öffne ihn erneut.

linux.copy.journallinkinvalidtitle = dieser Journal-Link ist nicht gültig.

linux.copy.journalneedsupdatebeforeit = dein Journal braucht eine Aktualisierung, bevor es diese Notizen entgegennehmen kann. sie warten auf diesem Computer.

linux.copy.journalsetupaction = ein Journal auf diesem Computer einrichten

linux.copy.journalsetupfailed = dein Journal konnte nicht vorbereitet werden. führe { $literal1 } in einem Terminal aus, um zu sehen, was Aufmerksamkeit braucht.

linux.copy.journalsetupinbrowser = schließ die Ersteinrichtung in deinem Browser ab.

linux.copy.journalsetupinstall = das Journal installieren

linux.copy.journalsetupnotinstalled = das Journal ist auf diesem Computer noch nicht installiert.

linux.copy.journalsetupopenfailed = dein Journal ist vorbereitet, aber der Browser hat sich nicht geöffnet. führe { $literal1 } in einem Terminal aus, um die Ersteinrichtung abzuschließen.

linux.copy.journalsetuppreparing = dein Journal wird vorbereitet…

linux.copy.keepdesktopactivityonwhilepaused = Desktop-Aktivität bei Pause anlassen

linux.copy.lastchecked = zuletzt geprüft

linux.copy.lastdelivery = letzte Zustellung

linux.copy.lastdeliveryvalue = letzte Zustellung: { $value }

linux.copy.linuxdoesnotclassifyprivatewindows = Linux stuft private Fenster nicht ein.

linux.copy.mark = mark

linux.copy.markunavailable = mark nicht verfügbar

linux.copy.moveit = es verschieben

linux.copy.movesolstonetmux = solstone für { $literal1 } in diese App verschieben?

linux.copy.needahandreachahumanwerehappytohelp = Hilfe nötig? meld dich. wir helfen gern.

linux.copy.needattention = brauchen Aufmerksamkeit

linux.copy.needsattention = braucht Aufmerksamkeit

linux.copy.newpairingcancelled = neue Kopplung abgebrochen

linux.copy.newpairingcancelledyourcurrentpairingstaysin = neue Kopplung abgebrochen. deine aktuelle Kopplung bleibt in Verwendung.

linux.copy.nologfilesareavailableyettryagainafterusing = noch keine Protokolldateien. versuch es noch einmal, nachdem du die App genutzt hast.

linux.copy.norecentlogsareavailableyettryagainafterusi = noch keine neueren Protokolle. versuch es noch einmal, nachdem du die App genutzt hast.

linux.copy.notpresented = nicht · vorgelegt

linux.copy.nothingthiscomputerhaskept = nichts, was dieser Computer behalten hat, ist über diesen Link in dieses Journal gegangen. du hast vielleicht den falschen Link eingefügt, oder etwas stimmt nicht. hol einen neuen Kopplungslink aus deinem Journal und versuch es noch einmal, oder schreib an { $literal1 }, und wir helfen.

linux.copy.nothingwaitinggoesintoyourjournaluntilyoudo = ohne Bestätigung geht nichts Wartendes ins Journal.

linux.copy.notpaired = nicht gekoppelt

linux.copy.notreachingyourjournalrightnow = dein Journal gerade nicht erreichbar

linux.copy.notthisdevice = nicht auf diesem Gerät

linux.copy.notyet = noch nicht

linux.copy.obsidian = { $literal1 }

linux.copy.obsidianwarning = dein Journal hat schon einen Vault namens { $vault } von einem anderen Gerät. wenn du fortfährst, gehen Änderungen von beiden Geräten in dein Journal.

linux.copy.obsidianwarningdate = dein Journal hat schon einen Vault namens { $vault } von einem anderen Gerät, zuletzt aktualisiert am { $date }. wenn du fortfährst, gehen Änderungen von beiden Geräten in dein Journal.

linux.copy.obsidianwarningdevice = dein Journal hat schon einen Vault namens { $vault } von { $device }. wenn du fortfährst, gehen Änderungen von beiden Geräten in dein Journal.

linux.copy.obsidianwarningdevicedate = dein Journal hat schon einen Vault namens { $vault } von { $device }, zuletzt aktualisiert am { $date }. wenn du fortfährst, gehen Änderungen von beiden Geräten in dein Journal.

linux.copy.off = aus

linux.copy.offmeansnonethreegoes = aus heißt, dass nichts davon in dein Journal geht, egal was auf deinem Desktop passiert.

linux.copy.ofinyourjournal = { $done } von { $total } in deinem Journal

linux.copy.omittedbytes = { $count ->
    [one] { $break }[{ $formatted } Byte ausgelassen]{ $break }
   *[other] { $break }[{ $formatted } Bytes ausgelassen]{ $break }
}

linux.copy.on = an

linux.copy.openthenetworkappinyourjournalandgetapairi = öffne die Ansicht Netzwerk in deinem Journal und hole einen Kopplungslink.

linux.copy.openyourjournal = dein Journal öffnen

linux.copy.otherfilesinstaywheretheyare = andere Dateien in { $folder } bleiben, wo sie sind.

linux.copy.pairadevice = Gerät koppeln

linux.copy.pairagain = erneut koppeln

linux.copy.pairing = wird gekoppelt…

linux.copy.pairingcancelledgetafreshpairinglinkfromyour = Kopplung abgebrochen. hol einen neuen Kopplungslink aus deinem Journal, wenn du so weit bist.

linux.copy.pairingdidntgothroughgetanewpairinglinkfro = die Kopplung ist nicht zustande gekommen. hol einen neuen Kopplungslink aus deinem Journal und versuch es noch einmal.

linux.copy.pairinglink = Kopplungslink

linux.copy.partthisvaultcant = ein Teil des Vaults ist nicht lesbar. prüfe die Berechtigungen der Unterordner. der Rest geht weiter in dein Journal.

linux.copy.pasteapairinglinkfromyourjournal = füge einen Kopplungslink aus deinem Journal ein.

linux.copy.pastepairinglink = Kopplungslink einfügen

linux.copy.pause = pausieren

linux.copy.paused = pausiert

linux.copy.pausing = wird pausiert…

linux.copy.quit = solstone beenden

linux.copy.quitfailed = die solstone-App konnte nicht beendet werden. versuch es noch einmal.

linux.copy.readinglogs = Protokolle werden gelesen…

linux.copy.readrecentlogs = neuere Protokolle lesen

linux.copy.readsettingsagain = Einstellungen erneut lesen

linux.copy.readthelogsbelowthenchoosewhethertosaveaco = lies die Protokolle unten und wähle dann, ob du eine Kopie speicherst.

linux.copy.readthesolstoneappsrecentlogsbeforesavinga = lies die letzten Protokolle der solstone-App, bevor du eine Kopie für den Support speicherst. von hier wird nichts gesendet.

linux.copy.recentlogs = letzte Protokolle

linux.copy.restarting = wird neu gestartet…

linux.copy.restartneeded = Neustart nötig

linux.copy.restartthesolstoneapp = die solstone-App neu starten

linux.copy.resume = fortsetzen

linux.copy.resuming = wird fortgesetzt…

linux.copy.s1 = Bildschirmfotos

linux.copy.s10counting = wird geprüft…

linux.copy.s10today = ab heute starten

linux.copy.s11 = wähle den Zeitraum und hole die Bildschirmfotos dann herein.

linux.copy.s12 = deine Bildschirmfotos konnten nicht gezählt werden.

linux.copy.s14 = ein Bildschirmfoto, das schon in deinem Journal ist, bleibt dort, wenn du es aus dem Ordner löschst.

linux.copy.s15 = was schon in deinem Journal ist, bleibt, wenn du pausierst oder das ausschaltest.

linux.copy.s16computer = Bildschirmfotos aus der Pause kommen nicht ins Journal.

linux.copy.s17 = Bildschirmfotos im Journal werden nicht erneut übernommen.

linux.copy.s19 = wartet darauf, in dein Journal zu gehen

linux.copy.s21 = wartet auf eine Aktualisierung des Journals. deine Bildschirmfotos warten auf diesem Computer.

linux.copy.s22 = Ordner

linux.copy.s23 = es kommt nur herein, was die solstone-App als Bildschirmfoto erkennt.

linux.copy.s7 = vor heute

linux.copy.s9 = du siehst vor dem Übernehmen, wie viele Bildschirmfotos es gibt.

linux.copy.saveacopy = Kopie speichern…

linux.copy.savesettings = Einstellungen speichern

linux.copy.saving = wird gespeichert…

linux.copy.savingcopy = Kopie wird gespeichert…

linux.copy.savingwritesexactlythepreviewabove = gespeichert wird genau das, was du oben siehst.

linux.copy.screen = Bildschirm

linux.copy.screenandaudioarepauseduntilyouresumedesktop = Bildschirm und Audio sind pausiert, bis du sie fortsetzt. Desktop-Aktivität läuft weiter.

linux.copy.screenandaudiostillpausedesktopactivitykeeps = wenn du das einschaltest, stoppt Pausieren Bildschirm und Audio, aber Desktop-Aktivität bleibt an.

linux.copy.screenaudiodesktopactivity = Bildschirm, Audio und Desktop-Aktivität

linux.copy.screenintakeiswaiting = Bildschirm-Annahme wartet

linux.copy.screenshotslookback76 = die letzten 30 Tage

linux.copy.screenshotslookback77 = die letzten 6 Monate

linux.copy.screenshotslookback78 = das letzte Jahr

linux.copy.screenshotslookback79 = alles

linux.copy.screenshotslookback80 = nichts von vor heute

linux.copy.seconds = Sekunden

linux.copy.segmentinterval = Segmentintervall

linux.copy.settings = Einstellungen

linux.copy.settingsactivityonlyhelp = nur Desktop-Aktivität. Bildschirm und Ton sind aus.

linux.copy.settingssaved = Einstellungen gespeichert.

linux.copy.solstoneappcantread = die solstone-App kann diesen Vault nicht lesen. prüfe, dass sein Ordner da ist und dass das Laufwerk, auf dem er liegt, verbunden ist. in deinem Journal ändert sich nichts, solange er nicht erreichbar ist.

linux.copy.solstoneappcouldntsave = die solstone-App konnte den Stand für diesen Vault nicht speichern. prüfe, ob auf diesem Computer Platz frei ist.

linux.copy.solstoneappdidntfind = die solstone-App hat auf diesem Computer keinen Vault gefunden. wähle stattdessen seinen Ordner.

linux.copy.solstoneapptakesnotesone = die solstone-App nimmt Notizen aus einem Vault auf diesem Computer entgegen. zuerst gehen alle in dein Journal, danach jede geänderte Notiz. dein Vault bleibt, wie er ist.

linux.copy.somenotescouldntgo = einige Notizen haben es nicht in dein Journal geschafft. die solstone-App versucht sie beim nächsten Start erneut.

linux.copy.somethingansweredinsteadjournal = etwas hat statt deines Journals geantwortet

linux.copy.somethingansweredthiscomputerat = unter { $address } hat etwas diesem Computer geantwortet, und es ist nicht das Journal, mit dem dieser Computer gekoppelt ist. das kann ein anderes Gerät sein, das diese Adresse jetzt nutzt, oder dein Journal, wenn seine Identität zurückgesetzt wurde. wenn die mark unter "was geantwortet hat" zu der passt, die dein Journal jetzt zeigt, kopple diesen Computer erneut.

linux.copy.somethingansweredthiscomputerthrough = dieser Computer hat über das Relay eine Antwort erhalten. sie kam nicht vom gekoppelten Journal. bei einer direkten Verbindung wäre das eindeutiger.

linux.copy.starting = wird gestartet…

linux.copy.startpaused = pausiert starten

linux.copy.startthesolstoneapp = die solstone-App starten

linux.copy.statusunavailable = Status nicht verfügbar

linux.copy.syncingjournal = wird mit deinem Journal abgeglichen…

linux.copy.takestmuxsessionsallit = nimmt deine { $literal1 }-Sitzungen entgegen. alles geht in dein Journal. braucht { $literal1 } auf diesem Computer und funktioniert über { $literal2 } und ohne Desktop-Umgebung.

linux.copy.terminal = Terminal

linux.copy.thatdoesntmatch = das stimmt nicht überein

linux.copy.thatfolderisntobsidian = dieser Ordner ist kein { $literal1 }-Vault, deshalb hat die solstone-App ihn nicht hinzugefügt. wähle den eigenen Ordner des Vaults.

linux.copy.thatfoldersnamecan = dieser Ordnername ist in deinem Journal als Vault-Name nicht zulässig. benenne den Ordner um und versuch es erneut.

linux.copy.thatpairinglinkisntonethesolstoneappcanrea = diesen Kopplungslink kann die solstone-App nicht lesen. hol einen neuen Kopplungslink aus deinem Journal und versuch es noch einmal.

linux.copy.thefolderisntonthiscomputer = der Ordner { $folder } ist nicht mehr auf diesem Computer.

linux.copy.thelogpreviewwaslimitedmorelogtextmaybeava = { $ws1 }[die Protokollvorschau war begrenzt; mehr Protokolltext ist vielleicht verfügbar]{ $ws1 }

linux.copy.thepairingchangedwhileyouwerecheckingitsmark = die Kopplung hat sich geändert, während du ihre mark geprüft hast. prüfe die aktuelle mark, bevor du bestätigst.

linux.copy.thepairingwindowclosedgetanewpairinglinkfro = das Kopplungsfenster ist zu. hol einen neuen Kopplungslink aus deinem Journal und versuch es noch einmal.

linux.copy.thesetakeeffectthenexttimethesolstoneappsta = Änderungen an "nur Aktivität" gelten ab dem nächsten Start der solstone-App.

linux.copy.thesolstoneappcannowconnecttoyourjournal = die solstone-App kann sich jetzt mit deinem Journal verbinden.

linux.copy.thesolstoneapphasntansweredyetcheckforades = die solstone-App antwortet noch nicht. schau nach, ob eine Anfrage zur Desktop-Freigabe offen ist, und prüfe dann den Status.

linux.copy.thesolstoneapprestartedwithyoursavedsettings = die solstone-App ist mit deinen gespeicherten Einstellungen neu gestartet.

linux.copy.thewindowcouldntstartopenxfordetails = das Fenster konnte nicht starten. öffne { $path } für Details.

linux.copy.thewindowcouldntstarttryopeningitagain = das Fenster konnte nicht starten. versuch, es erneut zu öffnen.

linux.copy.thewindowneedsgtk46ornewercouldntloadits = das Fenster braucht { $literal1 } ab 4.6. Desktop-Bibliotheken konnten nicht geladen werden. öffne { $path } für Details.

linux.copy.thisisjournal = das ist dein Journal

linux.copy.thismovessolstonetmuxinto = das verschiebt solstone für { $literal1 } in diese App, und es endet endgültig. was noch wartet, geht über diese App in dein Journal, und was nicht gehen kann, bleibt auf diesem Computer. wenn diese App noch nicht gekoppelt ist, koppelt sie sich mit dem Journal, das solstone für { $literal1 } nutzt.

linux.copy.thisstartsthesolstoneappnowandatsigninopen = das startet die solstone-App jetzt und bei der Anmeldung. dieses Fenster allein zu öffnen startet die Annahme nicht.

linux.copy.toolargebring = zu groß zum Hereinholen

linux.copy.tryagain = erneut versuchen

linux.copy.turningthisoffstopsbringing = wenn du das ausschaltest, kommen keine Änderungen mehr herein. was schon in deinem Journal ist, bleibt dort, und was wartet, bleibt auf diesem Computer, bis du es wieder einschaltest.

linux.copy.turnoff = ausschalten

linux.copy.unavailable = nicht verfügbar

linux.copy.updateshow = sind automatische Aktualisierungen an, aktualisiert sich die App zusammen mit deinem Journal, wenn das solstone-Installationsprogramm beide auf diesem Computer eingerichtet hat. sonst führe das solstone-Installationsprogramm erneut mit --upgrade aus.

linux.copy.updatesjournalversion = Journalversion

linux.copy.usethisvault = diesen Vault nutzen

linux.copy.vault = Vault

linux.copy.vaultsthiscomputer = Vaults auf diesem Computer

linux.copy.vaultwiththisnameis = ein Vault mit diesem Namen ist schon in deinem Journal

linux.copy.versionvalue = App-Version: { $value }

linux.copy.viewdetails = Details anzeigen

linux.copy.waitingforthesolstoneapptoanswerifyourdeskt = wartet auf die solstone-App. wenn die Desktop-Umgebung fragt, was du freigibst, wähle es dort aus.

linux.copy.waitingforyoutoconfirmyourjournalsmark = wartet darauf, dass du die mark deines Journals bestätigst

linux.copy.waitingjournalupdate = wartet auf eine Aktualisierung des Journals

linux.copy.waitingreachjournal = wartet darauf, dein Journal zu erreichen

linux.copy.waitingtosync = wartet auf den Abgleich

linux.copy.waitingvalue = wartet auf den Abgleich: { $value }

linux.copy.webaddressesturnsondesktopaccessibility = Webadressen (aktiviert Desktop-Bedienungshilfen)

linux.copy.whatanswered = was geantwortet hat

linux.copy.windowtitles = Fenstertitel

linux.copy.windowtitlesleftoutofdesktopactivity = von der Desktop-Aktivität ausgeschlossene Fenstertitel

linux.copy.yesthisismyjournal = ja, das ist mein Journal

linux.copy.your = dein

linux.copy.yourcurrentpairingstaysinuseuntilyouconfirm = deine aktuelle Kopplung bleibt in Verwendung, bis du diese mark bestätigst.

linux.copy.yourjournalnotsetupyet = dein Journal, noch nicht eingerichtet

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap = die mark deines Journals ist bestätigt, aber die solstone-App konnte nicht neu starten. versuch es noch einmal.

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap2 = die mark deines Journals ist bestätigt, aber die solstone-App braucht Aufmerksamkeit. prüfe die Details und versuch es noch einmal.

linux.copy.yourjournalsmarkunavailablerightnow = die mark deines Journals, gerade nicht verfügbar

linux.copy.yoursettingsaresavedbutthesolstoneappcouldn = deine Einstellungen sind gespeichert, aber die solstone-App konnte nicht neu starten. versuch es noch einmal.

linux.copy.yoursettingsaresavedrestartthesolstoneappto = deine Einstellungen sind gespeichert. starte die solstone-App neu, um sie jetzt zu nutzen.

linux.copy.yoursettingschangedoutsidethiswindowreadthem = deine Einstellungen haben sich außerhalb dieses Fensters geändert. lies sie erneut, bevor du speicherst.

linux.copy.yousaidthismarkdoesntmatchtheoneyourjourna2 = du hast gesagt, diese mark stimmt nicht mit der überein, die dein Journal zeigt. deine aktuelle Kopplung bleibt in Verwendung. hol einen neuen Kopplungslink aus deinem Journal, oder schreib an { $literal1 }, und wir helfen.

linux.desktop.clipboardcommandexitedunsuccessfully = Zwischenablage-Befehl ohne Erfolg beendet

linux.desktop.couldnotopenyourjournalwaitforthesolstoneap = dein Journal konnte nicht geöffnet werden. warte, bis die solstone-App wieder verbunden ist, und versuch es noch einmal.

linux.desktop.couldntcopyrunsolstonelinuxabouttoselectand = Kopieren ist nicht gelungen. führe `{ $literal1 } about` aus, um deine Versionen auszuwählen und zu kopieren.

linux.desktop.couldntcopywithoutxinstallitorrunsolstonel = ohne { $value1 } ist Kopieren nicht gelungen. installiere es, oder führe `{ $literal1 } about` aus, um deine Versionen auszuwählen und zu kopieren.

linux.desktop.observercommandmustberoutedbytherunloopowne = der Observer-Befehl muss vom Eigentümer der Run-Loop geleitet werden

linux.doctor.cantreachyourdesktopxlogoutandbackintore = Desktop nicht erreichbar ({ $value1 }). melde dich ab und wieder an.

linux.doctor.couldnotreachthesessionbustocheckthepaneli = der Session-Bus war nicht erreichbar, um das Panel-Symbol zu prüfen

linux.doctor.couldnotreadloginsessionsx = Anmeldesitzungen konnten nicht gelesen werden: { $error }

linux.doctor.couldnotstarttheprobex = die Prüfung konnte nicht gestartet werden: { $error }

linux.doctor.displaynotsetstartsolstonelinuxfromthex11gr = { $literal1 } nicht gesetzt. starte { $literal2 } aus der grafischen { $literal3 }-Sitzung

linux.doctor.followingsessionxwayland = folgt der Sitzung { $session } (wayland)

linux.doctor.followingsessionxx11onx = folgt der Sitzung { $session } (x11 auf { $display })

linux.doctor.gnomeneedsanextensionrunsolstonelinuxpanelic = { $literal1 } braucht eine Erweiterung. führe { $literal2 } aus

linux.doctor.gstreamerinitializationfailedxinstallgstreamer = { $literal1 }-Initialisierung fehlgeschlagen: { $error }. installiere { $literal1 } 1.x

linux.doctor.label.desktopsession = Desktop-Sitzung

linux.doctor.label.fail = fail

linux.doctor.label.gstreamer = gstreamer

linux.doctor.label.na = n/a

linux.doctor.label.ok = ok

linux.doctor.label.panelicon = Panel-Symbol

linux.doctor.label.portal = xdg-desktop-portal

linux.doctor.label.pulse = pipewire (pulse)

linux.doctor.label.sessiontype = Sitzungstyp

linux.doctor.label.synchealth = Zustand des Abgleichs

linux.doctor.label.systemduser = systemd --user

linux.doctor.label.warn = warn

linux.doctor.label.x11capture = x11-Bildschirmquelle

linux.doctor.nodesktopsessionofyoursonthis = du hast auf diesem Computer keine Desktop-Sitzung. Bildschirm und Audio brauchen eine

linux.doctor.nodesktopsessionofyoursonthiscomputernothing = du hast auf diesem Computer keine Desktop-Sitzung. Bildschirm und Audio warten, bis du dich hier anmeldest (Remote-Sitzungen zählen nicht)

linux.doctor.notapplicablenognomeshellonthesessionbus = nicht zutreffend (keine { $literal1 }-Shell am Session-Bus)

linux.doctor.notapplicablenox11display = nicht zutreffend (kein { $literal1 }-Display)

linux.doctor.notapplicablewaylandsession = nicht zutreffend (wayland-Sitzung)

linux.doctor.notregisterednotneededonx11usingximagesrc = nicht registriert; nicht nötig auf { $literal1 } (nutzt { $literal2 })

linux.doctor.okbrowserregistrationchromechromiumedgeandfir = ok{ $ws1 }Browser-Registrierung{ $ws2 }Chrome, Chromium, Edge und Firefox

linux.doctor.okfirefoxsnapallowedtostartthesolstoneapp = ok{ $ws1 }Firefox (snap){ $ws2 }darf die solstone-App starten

linux.doctor.okfirefoxsnapasksyouoncetoletitstarttheso = ok{ $ws1 }Firefox (snap){ $ws2 }fragt dich einmal, ob er die solstone-App starten darf

linux.doctor.orgfreedesktopportaldesktopnotregisteredon = { $literal1 } nicht am Session-Bus registriert. installiere oder starte { $literal2 }

linux.doctor.orgfreedesktopportaldesktopregisteredonsession = { $literal1 } am Session-Bus registriert

linux.doctor.pipewiresrcvp8encandwebmmuxavailable = pipewiresrc, vp8enc und webmmux verfügbar

linux.doctor.probepanickedinspectservicelogsandretry = die Prüfung ist abgestürzt. sieh in die Dienstprotokolle und versuch es erneut

linux.doctor.pulseaudiocompatibleserverreachable = { $literal1 }-kompatibler Server erreichbar

linux.doctor.pulseaudiocompatibleserverunreachablexstartpip = { $literal1 }-kompatibler Server nicht erreichbar: { $error }. starte { $literal2 } Pulse oder { $literal1 }

linux.doctor.screenaudioanddesktopactivityareoff = Bildschirm, Audio und Desktop-Aktivität sind aus

linux.doctor.sessionbusprobefailedxstartagraphicalsession = Session-Bus-Prüfung fehlgeschlagen: { $error }. starte eine grafische Sitzung und sieh nach, dass { $literal1 } installiert ist

linux.doctor.sessionbusunreachablexstartagraphicalsession = Session-Bus nicht erreichbar: { $error }. starte eine grafische Sitzung und sieh nach, dass { $literal1 } installiert ist

linux.doctor.systemctlusernotreachableruninsideasystemdus = { $literal1 } nicht erreichbar. führe es in einer systemd-Benutzersitzung aus

linux.doctor.systemctlusernotreachablexruninsideasystemd = { $literal1 } nicht erreichbar: { $error }. führe es in einer systemd-Benutzersitzung aus

linux.doctor.thegnomeextensionisinstalledbutoffrunsolston = die { $literal1 }-Erweiterung ist installiert, aber aus. führe { $literal2 } aus

linux.doctor.thegnomeextensionisonbutnopaneliconyetlog = die { $literal1 }-Erweiterung ist an, aber das Panel-Symbol fehlt noch. wenn das so bleibt, melde dich ab und wieder an

linux.doctor.thepaneliconextensionisinstalledlogoutandba = die Panel-Symbol-Erweiterung ist installiert. melde dich ab und wieder an, um abzuschließen

linux.doctor.thisdesktopcanshowthepanelicon = Desktop unterstützt das Panel-Symbol

linux.doctor.timedoutafter2schecktheuserdbussessionand = Zeitüberschreitung nach 2 s. prüfe die D-Bus-Benutzersitzung und { $literal1 }

linux.doctor.unrecognizedsessiontypexwaylandorx11required = Sitzungstyp '{ $value }' nicht erkannt. { $literal1 } oder { $literal2 } nötig

linux.doctor.warnbrowserregistrationmissingoroutofdatefor = warn{ $ws1 }Browser-Registrierung{ $ws2 }für { $value1 } fehlen Einträge oder sie sind veraltet. starte die solstone-App, um die Einträge neu zu schreiben

linux.doctor.warnchromiumsnapcantreachthesolstoneappasn = warn{ $ws1 }Chromium (snap){ $ws2 }erreicht die solstone-App nicht. ein snap von Chromium kann sie nicht starten. nimm Chrome, Edge oder Firefox

linux.doctor.warnfirefoxsnapasksyouoncetoletitstartthe = warn{ $ws1 }Firefox (snap){ $ws2 }fragt dich einmal, ob er die solstone-App starten darf. doctor konnte nicht lesen, was du geantwortet hast

linux.doctor.warnxcantreachthesolstoneappfrominsideafl = warn{ $ws1 }{ $id }{ $ws1 }erreicht die solstone-App aus einem flatpak nicht. nimm Chrome, Edge oder Firefox, außerhalb von flatpak installiert

linux.doctor.wayland = wayland

linux.doctor.x11randrandximagesrcavailable = { $literal1 } RandR und { $literal2 } verfügbar

linux.doctor.x11randrunavailablexcheckdisplayandxserverr = { $literal1 } RandR nicht verfügbar: { $error }. prüfe { $literal2 } und die RandR-Unterstützung des X-Servers

linux.doctor.x11usingximagesrccapture = x11 (Bildschirm über { $literal1 })

linux.doctor.xcheckthatsystemdlogindisrunning = { $value1 }. prüfe, dass { $literal1 } läuft

linux.doctor.xdgsessiontypenotsetwaylandor = { $literal1 } nicht gesetzt. { $literal2 } oder { $literal3 } nötig

linux.doctor.ximagesrcmissinginstallthegstreamergoodplugins = { $literal1 } fehlt. installiere das Paket { $literal2 } good plugins

linux.doctor.yourdesktopsessionisnttheoneinfrontofthes = deine Desktop-Sitzung ist nicht am Bildschirm aktiv. Bildschirm und Audio warten, bis sie aktiv ist

linux.export.savingfromjournal = Kopie aus deinem Journal wird gespeichert.

linux.folders.addfolder = Ordner hinzufügen

linux.folders.addfolderplus = + Ordner hinzufügen

linux.folders.allfolders = alle Ordner

linux.folders.alreadyadded = { $folder } wurde bereits hinzugefügt.

linux.folders.backfillstatus = ältere Tage werden nach den neueren verarbeitet. den Fortschritt siehst du unter Status in deinem Journal.

linux.folders.bringinmany = { $count } Elemente übernehmen

linux.folders.bringinolder = ältere Dateien übernehmen

linux.folders.bringinone = 1 Element übernehmen

linux.folders.cantreadmany = { $count } Dateien konnten nicht gelesen werden.

linux.folders.cantreadone = 1 Datei konnte nicht gelesen werden.

linux.folders.checkingfolder = dieser Ordner wird geprüft …

linux.folders.chooseatleastone = wähle mindestens einen Typ zur Übernahme aus.

linux.folders.choosefolder = Ordner wählen

linux.folders.cli = Ordner: { $state }

linux.folders.estgloss = Dateien, die innerhalb von 5 Minuten bearbeitet wurden, teilen sich ein Segment. Dateien, von denen nur Details übernommen werden, brauchen keine Gedanken.

linux.folders.estheading = geschätzter Aufwand in deinem Journal

linux.folders.estoffline = Schätzung nicht verfügbar, solange dein Journal offline ist. du kannst trotzdem bestätigen. die Dateien warten dann auf diesem Computer.

linux.folders.facetheading = Facette (optional)

linux.folders.facethelpactive = neue Segmente aus diesem Ordner werden { $facet } zugeordnet.

linux.folders.facethelpnone = wähle eine Facette für alle Segmente aus diesem Ordner.

linux.folders.facethelpsetup = jedes Segment aus diesem Ordner wird { $facet } zugeordnet.

linux.folders.facetjournalupdate = aktualisiere dein Journal, um eine Facette zu wählen.

linux.folders.facetnone = keine

linux.folders.facetoffline = Facetten sind nicht verfügbar, solange dein Journal offline ist.

linux.folders.facetunpaired = verbinde ein Journal, um eine Facette zu wählen.

linux.folders.fallbackmany = die Inhalte von { $count } Dateien konnten nicht hinzugefügt werden. deshalb wurden nur ihre Details übernommen.

linux.folders.fallbackone = der Inhalt von 1 Datei konnte nicht hinzugefügt werden. deshalb wurden nur ihre Details übernommen.

linux.folders.finishsetup = schließe die Einrichtung von { $folder } ab.

linux.folders.intro = wenn die Quelle eingeschaltet ist, nimmt die solstone-App Änderungen aus den gewählten Ordnern entgegen und fügt sie deinem Journal in Fünf-Minuten-Segmenten hinzu.

linux.folders.journalupdate = wartet auf eine Aktualisierung des Journals. Änderungen warten auf diesem Computer.

linux.folders.kind.documents = Dokumente

linux.folders.kind.documents.desc = PDFs und längere Dokumente. Änderungen werden übernommen, wenn eine Stunde lang nicht gespeichert wurde.

linux.folders.kind.notes = Notizen

linux.folders.kind.notes.desc = Markdown- und Textnotizen. Änderungen werden übernommen, während du sie bearbeitest.

linux.folders.kind.other = andere Dateien (nur Namen und Details)

linux.folders.kind.other.desc = Installationsprogramme, Audio- und Videodateien und andere Dateien. übernommen werden nur Namen, Größen und Dateidetails, niemals die Dateiinhalte.

linux.folders.kind.photos = Fotos

linux.folders.kind.photos.desc = Fotos und andere Bilder.

linux.folders.kind.screenshots = Bildschirmfotos

linux.folders.kind.screenshots.desc = Bildschirmfotos in diesem Ordner.

linux.folders.kind.transcripts = Transkripte

linux.folders.kind.transcripts.desc = Untertitel und gespeicherte Transkripte.

linux.folders.kindsgoingforward = Änderungen an dieser Auswahl gelten ab jetzt. was schon in deinem Journal ist, bleibt dort.

linux.folders.label = Ordner

linux.folders.many = { $count } Ordner

linux.folders.missing = { $folder } ist nicht mehr auf diesem Computer.

linux.folders.mount.confirmaction = von diesem Laufwerk lesen

linux.folders.mount.confirmempty = damit darf die solstone-App Dateien in diesem Ordner vom eingebundenen Laufwerk lesen, die zu deiner Auswahl passen könnten. dabei werden sie unter Umständen über das Netzwerk heruntergeladen. passende Dateien gelangen in dein Journal. gelesen werden nur Dateien, die zu den gewählten Typen und zum Zeitraum passen könnten, jeweils wenige auf einmal. sobald eine Datei in deinem Journal ist, entfernt die solstone-App ihre temporäre Kopie. speichert das Laufwerk selbst eine Kopie zwischen, bleibt sie dort, bis es sie entfernt.

linux.folders.mount.confirmsize =
    { $count ->
        [one] damit darf die solstone-App { $formatted } Datei (etwa { $size }) von diesem eingebundenen Laufwerk lesen. dabei wird sie unter Umständen über das Netzwerk heruntergeladen. wenn sie passt, gelangt sie in dein Journal. gelesen werden nur Dateien, die zu den gewählten Typen und zum Zeitraum passen könnten, jeweils wenige auf einmal. sobald die Datei in deinem Journal ist, entfernt die solstone-App ihre temporäre Kopie. speichert das Laufwerk selbst eine Kopie zwischen, bleibt sie dort, bis es sie entfernt.
       *[other] damit darf die solstone-App { $formatted } Dateien (etwa { $size }) von diesem eingebundenen Laufwerk lesen. dabei werden sie unter Umständen über das Netzwerk heruntergeladen. passende Dateien gelangen in dein Journal. gelesen werden nur Dateien, die zu den gewählten Typen und zum Zeitraum passen könnten, jeweils wenige auf einmal. sobald eine Datei in deinem Journal ist, entfernt die solstone-App ihre temporäre Kopie. speichert das Laufwerk selbst eine Kopie zwischen, bleibt sie dort, bis es sie entfernt.
    }

linux.folders.mount.confirmtitle = Dateien von diesem eingebundenen Laufwerk lesen?

linux.folders.mount.heading = Dateien auf diesem eingebundenen Laufwerk

linux.folders.mount.holdbackoff =
    { $count ->
        [one] { $formatted } Datei ({ $size }) wartet nach einem Lesefehler auf einen neuen Versuch.
       *[other] { $formatted } Dateien ({ $size }) warten nach einem Lesefehler auf einen neuen Versuch.
    }

linux.folders.mount.holdmetered =
    { $count ->
        [one] { $formatted } Datei ({ $size }) wartet auf eine ungetaktete Verbindung.
       *[other] { $formatted } Dateien ({ $size }) warten auf eine ungetaktete Verbindung.
    }

linux.folders.mount.holdpowersaver =
    { $count ->
        [one] { $formatted } Datei ({ $size }) wartet, bis der Energiesparmodus ausgeschaltet ist.
       *[other] { $formatted } Dateien ({ $size }) warten, bis der Energiesparmodus ausgeschaltet ist.
    }

linux.folders.mount.holdsleeping =
    { $count ->
        [one] { $formatted } Datei ({ $size }) wartet, bis dieser Computer aus dem Ruhezustand aufwacht.
       *[other] { $formatted } Dateien ({ $size }) warten, bis dieser Computer aus dem Ruhezustand aufwacht.
    }

linux.folders.mount.offnote = beim Lesen einer Datei auf einem eingebundenen Laufwerk kann sie über das Netzwerk heruntergeladen werden. die solstone-App liest deshalb erst Dateien von diesem Laufwerk, wenn du die Option einschaltest.

linux.folders.mount.onnote = es werden nur Dateien gelesen, die zu den gewählten Typen und zum Zeitraum passen könnten, jeweils wenige auf einmal. speichert das eingebundene Laufwerk eine Kopie zwischen, bleibt sie dort, bis es sie entfernt.

linux.folders.mount.previewoff =
    { $count ->
        [one] { $formatted } Datei ({ $size }) kann noch nicht übernommen werden, weil das Lesen von diesem eingebundenen Laufwerk ausgeschaltet ist.
       *[other] { $formatted } Dateien ({ $size }) können noch nicht übernommen werden, weil das Lesen von diesem eingebundenen Laufwerk ausgeschaltet ist.
    }

linux.folders.mount.previewon =
    { $count ->
        [one] davon wird { $formatted } Datei ({ $size }) von diesem eingebundenen Laufwerk gelesen.
       *[other] davon werden { $formatted } Dateien ({ $size }) von diesem eingebundenen Laufwerk gelesen.
    }

linux.folders.mount.reading =
    { $count ->
        [one] { $formatted } Datei ({ $size }) wird von diesem eingebundenen Laufwerk gelesen.
       *[other] { $formatted } Dateien ({ $size }) werden von diesem eingebundenen Laufwerk gelesen.
    }

linux.folders.mount.toggle = Dateien von diesem eingebundenen Laufwerk lesen

linux.folders.mount.waitingoff =
    { $count ->
        [one] { $formatted } Datei ({ $size }) wartet, weil das Lesen von diesem eingebundenen Laufwerk ausgeschaltet ist.
       *[other] { $formatted } Dateien ({ $size }) warten, weil das Lesen von diesem eingebundenen Laufwerk ausgeschaltet ist.
    }

linux.folders.needattentionmany = { $count } Ordner brauchen Aufmerksamkeit

linux.folders.norepeat = Elemente, die schon in deinem Journal sind, werden nicht erneut übernommen.

linux.folders.nothinguntilconfirm = aus diesem Ordner wird erst etwas übernommen, wenn du bestätigst.

linux.folders.off = dieser Ordner ist ausgeschaltet. was schon in deinem Journal ist, bleibt dort.

linux.folders.oneintro = wenn die Quelle eingeschaltet ist, nimmt die solstone-App Änderungen aus { $folder } entgegen und fügt sie deinem Journal in Fünf-Minuten-Segmenten hinzu.

linux.folders.openfolder = { $folder } öffnen

linux.folders.otheroff = nur Dateien der gewählten Typen gelangen in dein Journal. ist eine davon zu groß oder kann sie nicht gelesen werden, gelangen nur ihr Name und ihre Details hinein.

linux.folders.otheron = bei Dateien anderer oder unbekannter Typen gelangen nur Namen und Details in dein Journal. das gilt auch für Dateien der gewählten Typen, die zu groß sind oder nicht gelesen werden können.

linux.folders.overlapbody = Dateien, die sich an beiden Orten befinden, können doppelt in dein Journal gelangen. du kannst einen anderen Ordner wählen oder diesen trotzdem verwenden.

linux.folders.overlapchoose = anderen Ordner wählen

linux.folders.overlapoverride = diesen Ordner trotzdem verwenden

linux.folders.pausedcomputer = Änderungen warten auf diesem Computer.

linux.folders.pausedfolder = du hast den Abgleich für diesen Ordner pausiert. Änderungen warten auf diesem Computer, bis du den Abgleich fortsetzt.

linux.folders.preview = Vorschau

linux.folders.previewfailed = dieser Ordner konnte nicht gelesen werden, um seinen Inhalt zu zählen.

linux.folders.previewzero = 0 vorhandene Elemente ausgewählt

linux.folders.refused = die solstone-App kann diesen Ordner nicht öffnen. wähle einen anderen Ordner.

linux.folders.remove = Ordner entfernen

linux.folders.removebody = aus diesem Ordner gelangt nichts mehr in dein Journal. was schon in deinem Journal ist, bleibt dort, und in { $folder } ändert sich nichts.

linux.folders.removeheading = { $folder } aus der solstone-App entfernen?

linux.folders.scopenote = Unterordner sind inbegriffen. Downloads werden erst nach Abschluss berücksichtigt. versteckte Dateien werden übersprungen.

linux.folders.startfromtoday = ab heute beginnen

linux.folders.stays = was schon in deinem Journal ist, bleibt dort, wenn du eine Datei aus dem Ordner löschst, pausierst oder die Quelle ausschaltest.

linux.folders.two = { $first }, { $second }

linux.folders.unmounted = { $folder } ist gerade nicht eingebunden.

linux.folders.unpaired = Änderungen warten auf diesem Computer, bis du ein Journal verbindest.

linux.folders.unreadable = { $folder } kann nicht gelesen werden.

linux.folders.waiting = { $count } auf den Abgleich wartend

linux.folders.whatcomesin = was übernommen wird

linux.health.idleconfirmingwithyourjournal = Leerlauf, Bestätigung mit deinem Journal läuft

linux.health.idleconnected = Leerlauf, verbunden

linux.health.idleconnecting = Leerlauf, wird verbunden

linux.health.idleconnectionunavailableheldonthisdevice = Leerlauf, Verbindung nicht verfügbar (auf diesem Gerät zurückgehalten)

linux.health.idleconnectionunavailableheldonthisdevice2 = Leerlauf, Verbindung nicht verfügbar, auf diesem Gerät zurückgehalten

linux.health.idlenostatus = Leerlauf, kein Status

linux.health.idleofflineheldonthisdevice = Leerlauf, offline (auf diesem Gerät zurückgehalten)

linux.health.idleofflineheldonthisdevice2 = Leerlauf, offline, auf diesem Gerät zurückgehalten

linux.health.idlepairagain = Leerlauf, erneut koppeln

linux.health.idlepairingnotsaved = Leerlauf, Kopplung nicht gespeichert

linux.health.idlepairingrequired = Leerlauf, Kopplung nötig

linux.health.idlepairingunsafe = Leerlauf, Kopplung unsicher

linux.health.idlesyncing = Leerlauf, wird abgeglichen

linux.health.idlesyncuptodate = Leerlauf, Abgleich auf dem neuesten Stand

linux.health.idleupdaterequired = Leerlauf, Aktualisierung nötig

linux.health.journalmark = dein Journal:{ $ws1 }{ $paired }

linux.health.markclaim = { $spoken }{ $ws1 }({ $claim })

linux.health.markclaimed = angegeben, nicht überprüft

linux.health.n0pending = 0 ausstehend

linux.health.noidentitypresented = keine Identität angegeben

linux.health.onconfirmingwithyourjournal = an, Bestätigung mit deinem Journal läuft

linux.health.onconnected = an, verbunden

linux.health.onconnecting = an, wird verbunden

linux.health.onconnectionunavailableheldonthisdevice = an, Verbindung nicht verfügbar (auf diesem Gerät zurückgehalten)

linux.health.onconnectionunavailableheldonthisdevice2 = an, Verbindung nicht verfügbar, auf diesem Gerät zurückgehalten

linux.health.onnostatus = an, kein Status

linux.health.onofflineheldonthisdevice = an, offline (auf diesem Gerät zurückgehalten)

linux.health.onofflineheldonthisdevice2 = an, offline, auf diesem Gerät zurückgehalten

linux.health.onpairagain = an, erneut koppeln

linux.health.onpairingnotsaved = an, Kopplung nicht gespeichert

linux.health.onpairingrequired = an, Kopplung nötig

linux.health.onpairingunsafe = an, Kopplung unsicher

linux.health.onsyncing = an, wird abgeglichen

linux.health.onsyncuptodate = an, Abgleich auf dem neuesten Stand

linux.health.onupdaterequired = an, Aktualisierung nötig

linux.health.pendingunconfirmed = ausstehend, unbestätigt

linux.health.sighting = { $header }:{ $ws1 }was geantwortet hat:{ $ws2 }{ $answer }{ $ws3 }{ $paired }{ $footer }

linux.health.syncconfirmingwithyourjournal = Abgleich: Bestätigung mit deinem Journal läuft

linux.health.syncconnecteduptodate = Abgleich: verbunden; auf dem neuesten Stand

linux.health.syncconnecting = Abgleich: wird verbunden

linux.health.syncconnectingwaitwhilethisdeviceconnectstoy = Abgleich: wird verbunden. warte, bis sich dieses Gerät mit deinem Journal verbunden hat

linux.health.syncconnectionunavailableheldonthisdevice = Abgleich: Verbindung nicht verfügbar; auf diesem Gerät zurückgehalten

linux.health.syncconnectionunavailableheldonthisdevicerest = Abgleich: Verbindung nicht verfügbar; auf diesem Gerät zurückgehalten; starte die solstone-App neu; wenn das so bleibt, kopple dieses Gerät erneut

linux.health.syncconnectionunavailablerestartthesolstoneapp = Abgleich: Verbindung nicht verfügbar; starte die solstone-App neu; wenn das so bleibt, kopple dieses Gerät erneut

linux.health.synchealthconnectingwaitwhilethisdeviceconnec = Zustand des Abgleichs: wird verbunden. warte, bis sich dieses Gerät mit deinem Journal verbunden hat

linux.health.synchealthconnectionunavailablerestartthesolst = Zustand des Abgleichs: Verbindung nicht verfügbar; starte die solstone-App neu; wenn das so bleibt, kopple dieses Gerät erneut

linux.health.synchealthofflineheldonthisdevicewillretry = Zustand des Abgleichs: offline; auf diesem Gerät zurückgehalten; wird erneut versucht

linux.health.synchealthpairingnotsavedfixthisdevicespair = Zustand des Abgleichs: Kopplung nicht gespeichert; korrigiere die Kopplungsberechtigungen dieses Geräts und starte dann die solstone-App neu

linux.health.synchealthpairingunsaferepairthisdevicespair = Zustand des Abgleichs: Kopplung unsicher; stelle die Kopplung dieses Geräts wieder her und starte die solstone-App neu

linux.health.synchealthpairthisdevicewithyourjournal = Zustand des Abgleichs: kopple dieses Gerät mit deinem Journal

linux.health.synchealthpairthisdevicewithyourjournalagain = Zustand des Abgleichs: kopple dieses Gerät erneut mit deinem Journal

linux.health.synchealthupdaterequiredupdatethesolstoneapp = Zustand des Abgleichs: Aktualisierung nötig; aktualisiere die solstone-App

linux.health.synchealthwaitwhilethisdeviceconfirmswithyou = Zustand des Abgleichs: warte, bis dieses Gerät und dein Journal die Bestätigung abgeschlossen haben

linux.health.synchealthyourjournalisreceivingnotconfirmed = Zustand des Abgleichs: wird abgeglichen. von deinem Journal noch nicht bestätigt

linux.health.syncingfallback = wird abgeglichen...

linux.health.syncnostatus = Abgleich: kein Status

linux.health.syncnostatusfromthesolstoneapprightnow = Abgleich: gerade kein Status von der solstone-App

linux.health.syncnostatusthesolstoneappisnotrunningorha = Abgleich: kein Status; die solstone-App läuft nicht, oder hat noch keinen Status

linux.health.syncofflineheldonthisdevicewillretry = Abgleich: offline; auf diesem Gerät zurückgehalten; wird erneut versucht

linux.health.syncofflinewillretry = Abgleich: offline; wird erneut versucht

linux.health.syncpairagain = Abgleich: erneut koppeln

linux.health.syncpairagainpairthisdevicewithyourjournala = Abgleich: erneut koppeln; kopple dieses Gerät erneut mit deinem Journal

linux.health.syncpairingnotsaved = Abgleich: Kopplung nicht gespeichert

linux.health.syncpairingnotsavedfixthisdevicespairingper = Abgleich: Kopplung nicht gespeichert; korrigiere die Kopplungsberechtigungen dieses Geräts und starte dann die solstone-App neu

linux.health.syncpairingrequired = Abgleich: Kopplung nötig

linux.health.syncpairingrequiredpairthisdevicewithyourjou = Abgleich: Kopplung nötig; kopple dieses Gerät mit deinem Journal

linux.health.syncpairingunsafe = Abgleich: Kopplung unsicher

linux.health.syncpairingunsaferepairthisdevicespairingand = Abgleich: Kopplung unsicher; stelle die Kopplung dieses Geräts wieder her und starte die solstone-App neu

linux.health.syncpairthisdevicewithyourjournal = Abgleich: kopple dieses Gerät mit deinem Journal

linux.health.syncpairthisdevicewithyourjournalagain = Abgleich: kopple dieses Gerät erneut mit deinem Journal

linux.health.syncprogress = Abgleich: { $progress }

linux.health.syncsyncingyourjournalisreceivingnotconfirmed = Abgleich: läuft. von deinem Journal noch nicht bestätigt

linux.health.syncupdaterequiredupdatethesolstoneapp = Abgleich: Aktualisierung nötig; aktualisiere die solstone-App

linux.health.syncupdatethesolstoneapp = Abgleich: aktualisiere die solstone-App

linux.health.syncuptodate = Abgleich: auf dem neuesten Stand

linux.health.syncwaitwhilethisdeviceconfirmswithyourjourn = Abgleich: warte, bis dieses Gerät und dein Journal die Bestätigung abgeschlossen haben

linux.health.syncwaitwhilethisdeviceconnectstoyourjournal = Abgleich: warte, bis sich dieses Gerät mit deinem Journal verbunden hat

linux.health.thesolstoneappisnotrunningorhasnostatusyet = die solstone-App läuft nicht, oder hat noch keinen Status

linux.health.unknownjournalseenatx = unbekanntes Journal unter { $address } erkannt

linux.health.unknownjournalseenthroughtherelay = unbekanntes Journal über das Relay erkannt

linux.health.uptodateat = Zustand des Abgleichs: auf dem neuesten Stand ({ $timestamp })

linux.health.waitingforyoutoconfirmyourjournalsmarknothi = deine Bestätigung der mark deines Journals steht noch aus. bis dahin kommt nichts von dem, was noch wartet, in dein Journal.{ $ws1 }wenn du so weit bist, führe aus: { $literal2 }

linux.home.addmoresub = dieser Computer, dein Journal, Importe

linux.home.discoverynotnow = nicht jetzt

linux.home.discoveryobsidianheading = auf diesem Computer gefunden: Obsidian

linux.home.discoveryobsidianmany = { $count ->
    [one] { $display } Vault verfügbar. wähle einen aus, um Notizen in dein Journal zu bringen.
   *[other] { $display } Vaults verfügbar. wähle einen aus, um Notizen in dein Journal zu bringen.
}

linux.home.discoveryobsidianone = richte Obsidian ein, um Notizen aus { $vault } in dein Journal zu bringen.

linux.home.discoveryturnon = einrichten

linux.import.allhistory = der gesamte Importverlauf in deinem Journal

linux.import.attention = braucht Aufmerksamkeit

linux.import.cancel.a11y = { $name } abbrechen

linux.import.cannotconvert = dieses Gerät kann dieses Foto nicht umwandeln

linux.import.checkingdetail = die vollständige Datei wird geprüft

linux.import.checkingfile = Datei wird geprüft

linux.import.delivered = hat dein Journal erreicht

linux.import.expired = abgelaufen

linux.import.explanation = fügt jede Datei hinzu, die du hier wählst oder ins Fenster ziehst. dein Journal erkennt den Dateityp.

linux.import.explanationnodrop = fügt jede Datei hinzu, die du hier wählst. dein Journal erkennt, was es ist.

linux.import.filekind = dein Journal kann diese Art von Datei nicht entgegennehmen

linux.import.filemissing = die Kopie auf diesem Gerät fehlt

linux.import.filenotread = das konnte nicht gelesen werden. füge es erneut hinzu

linux.import.filetoolarge = zu groß für dein Journal

linux.import.fileunreadable = die Kopie auf diesem Gerät konnte nicht mehr gelesen werden. entferne sie und wähle die Datei erneut aus.

linux.import.held = geht gerade nicht ins Journal. der Grund steht dabei.

linux.import.integritymismatch = die Datei ist nicht unversehrt angekommen. versuche, sie erneut zu senden.

linux.import.inyourjournalrel = hat dein Journal erreicht · { $when }

linux.import.journalrefusal = dein Journal konnte das nicht annehmen.

linux.import.moreimports = weitere Importe

linux.import.moreimportssub = Anleitungen, Optionen und der Importverlauf in deinem Journal

linux.import.namedrefusal = { $name }: { $reason }

linux.import.noroom = auf diesem Gerät ist nicht genug Platz

linux.import.nospacejournal = für diese Datei mit { $total } reicht der Platz gerade nicht aus. gib am Speicherort deines Journals Platz frei oder brich unvollständige Importe ab. versuch es dann noch einmal.

linux.import.nothingwassaved = nichts wurde auf diesem Gerät gespeichert.

linux.import.nothingyet = noch nichts.

linux.import.pairagain = dein Journal akzeptiert das Gerät nicht mehr. Importe warten hier bis zur neuen Kopplung.

linux.import.paused = pausiert

linux.import.pauseddetail = bei { $sent } von { $total } pausiert. sobald dein Journal bereit ist, geht es hier weiter.

linux.import.progressof = { $sent } von { $total }

linux.import.progresspercent = { $sent } von { $total } ({ $percent } %)

linux.import.readytoreview = bereit zum Prüfen

linux.import.recentrow.a11y = { $name }, hat dein Journal erreicht, { $when }. in deinem Journal öffnen.

linux.import.remove.a11y = { $name } entfernen

linux.import.removeerror = dies konnte nicht entfernt werden. versuch es noch einmal.

linux.import.removereadytoreview = das entfernt die Kopie auf diesem Gerät. die wartende Kopie in deinem Journal bleibt dort, bis du sie verwirfst oder sie abläuft.

linux.import.resumingfrom = weiter ab { $sent } von { $total }

linux.import.reviewdetail = in deinem Journal gespeichert. Vorschau anzeigen und bestätigen, um zu starten.

linux.import.reviewdetailhour = in deinem Journal gespeichert. prüfe innerhalb einer Stunde, bevor dein Journal die wartende Kopie entfernt.

linux.import.reviewexpireddetail = die wartende Kopie in deinem Journal ist abgelaufen. die Datei ist noch auf diesem Gerät.

linux.import.reviewinjournal = in deinem Journal prüfen

linux.import.reviewinjournal.a11y = { $name } in deinem Journal prüfen

linux.import.saved = auf diesem Gerät gespeichert: { $count }

linux.import.saving = wird auf diesem Gerät gespeichert: { $saved } von { $total }

linux.import.sendagain = erneut zum Prüfen senden

linux.import.sendagain.a11y = { $name } erneut zum Prüfen senden

linux.import.sending = wird gesendet

linux.import.sendingellipsis = wird an dein Journal gesendet…

linux.import.sendingtojournal = wird an dein Journal gesendet.

linux.import.sizebytes = { $size } B

linux.import.sizegb = { $size } GB

linux.import.sizekb = { $size } KB

linux.import.sizemb = { $size } MB

linux.import.stageddays = { $count ->
    [one] { $display } Tag steht in deinem Journal bereit zum Prüfen.
   *[other] { $display } Tage stehen in deinem Journal bereit zum Prüfen.
}

linux.import.stagedfallback = bereit zum Prüfen in deinem Journal.

linux.import.stagedfile = { $file } steht in deinem Journal bereit zum Prüfen.

linux.import.stagedthoughts = { $count ->
    [one] { $display } Gedanke steht in deinem Journal bereit zum Prüfen.
   *[other] { $display } Gedanken stehen in deinem Journal bereit zum Prüfen.
}

linux.import.stagedthoughtsdays = { $thoughts ->
    [one] { $thoughtsDisplay } Gedanke aus { $days ->
        [one] { $daysDisplay } Tag
       *[other] { $daysDisplay } Tagen
    } steht in deinem Journal bereit zum Prüfen.
   *[other] { $thoughtsDisplay } Gedanken aus { $days ->
        [one] { $daysDisplay } Tag
       *[other] { $daysDisplay } Tagen
    } stehen in deinem Journal bereit zum Prüfen.
}

linux.import.statusneedsyou = Importe brauchen deine Aufmerksamkeit

linux.import.statusneedsyousub = öffne den Import, um zu sehen, warum.

linux.import.statusreadytoreview = { $count ->
    [one] { $display } Import bereit zum Prüfen
   *[other] { $display } Importe bereit zum Prüfen
}

linux.import.statusreadytoreviewsub = öffne den Import, um zu prüfen und zu starten.

linux.import.statusrow.a11y = Import, { $detail }.

linux.import.steperror = dieser Schritt konnte nicht abgeschlossen werden. versuch es noch einmal.

linux.import.storeerror = die Importe auf diesem Computer konnten nicht gelesen werden. nichts wurde entfernt.

linux.import.tile.a11y = Import, { $state }. { $detail }.

linux.import.trynow.a11y = { $name } jetzt versuchen

linux.import.uploadexpired = dieser unvollständige Import ist nicht mehr in deinem Journal. versuch es noch einmal, um von vorn zu beginnen.

linux.import.waitforjournal = Importe warten auf diesem Gerät, bis du ein Journal verbindest.

linux.import.waitformark = Importe warten, bis du die mark deines Journals bestätigst.

linux.import.waitforupdate = Importe warten, bis dein Journal aktualisiert ist.

linux.import.waiting = wartet

linux.import.waitingdetail = wartet auf dein Journal

linux.import.waitingforjournal = wartet auf dein Journal.

linux.import.waitingforjournalshort = wartet auf dein Journal

linux.import.waitingforyourreview = wartet auf deine Prüfung

linux.import.waitingreconnect = wartet, bis dein Journal wieder verbunden ist.

linux.journalmark.journal = Journal: { $value1 }·{ $value2 }

linux.journalmark.journaljournal = Journal: dein Journal

linux.journalmark.journalnotpaired = Journal: nicht gekoppelt

linux.journalmark.journalsmarkunavailableright = mark deines Journals: gerade nicht verfügbar

linux.journalmark.markwordsyougavedon = die Wörter der mark, die du angegeben hast, stimmen nicht mit der mark des Journals überein, deshalb ist dieser Computer nicht gekoppelt. prüfe die Wörter, hol einen neuen Kopplungslink aus deinem Journal und kopple erneut.

linux.journalmark.markwordsyougavedon2 = die Wörter der mark, die du angegeben hast, stimmen nicht mit der mark des Journals überein.

linux.journalmark.notchangedcurrentpairingstays = unverändert. deine aktuelle Kopplung bleibt bestehen. nichts, was dieser Computer behalten hat, ist über diesen Link bei jenem Journal angekommen.

linux.journalmark.notpairedgetfreshpairing = nicht gekoppelt. hol einen neuen Kopplungslink aus deinem Journal und kopple diesen Computer.

linux.journalmark.pairingcancelledcurrentpairingstays = Kopplung abgebrochen. deine aktuelle Kopplung bleibt bestehen.

linux.journalmark.pairingcancelledgetfreshpairing = Kopplung abgebrochen. hol einen neuen Kopplungslink aus deinem Journal und kopple erneut, wenn du so weit bist.

linux.journalmark.pastepairinglinkfromjournal = füge den Kopplungslink aus deinem Journal ein und drücke dann Enter:{ $ws1 }

linux.journalmark.setupfailedpairinglinkwas = Ersteinrichtung fehlgeschlagen: der Kopplungslink war nicht gültig.

linux.journalmark.yousaidthismarkdoesn = du hast gesagt, diese mark stimmt nicht mit der überein, die dein Journal zeigt, deshalb ist dieser Computer nicht gekoppelt. du hast vielleicht den falschen Link eingefügt, oder etwas stimmt nicht. hol einen neuen Kopplungslink aus deinem Journal und kopple erneut, oder schreib an { $literal1 }, und wir helfen.

linux.metadata.autostartcomment = die solstone-App nimmt entgegen, was du mit ihr teilst, und das alles geht in dein Journal

linux.metadata.autostartname = solstone-App

linux.metadata.gnomedescription = Helfer für Desktop-Aktivität für { $command }

linux.metadata.gnomename = solstone-Aktivitätshelfer

linux.metadata.kwindescription = KWin-Aktivitätshelfer für { $command }

linux.metadata.kwinname = solstone-Aktivitätshelfer

linux.metadata.name = solstone

linux.metadata.packagedescription = die solstone-App für Linux. sie nimmt Bildschirm und Audio entgegen, die du mit ihr teilst, und das alles geht in dein Journal.

linux.metadata.packagesummary = die solstone-App für Linux: was du teilst, geht in dein Journal

linux.metadata.service = solstone-App für Linux

linux.notification.copied = kopiert

linux.notification.screenelementsmissing = die Bildschirm-Annahme kann nicht starten: in { $literal1 } fehlen { $elements }. installiere die { $literal2 }-, good- und base-Plugins für { $literal1 } mit deinem Paketmanager. wähle dann auf der Bildschirmseite "erneut versuchen".

linux.notification.screenelementsmissingx11 = die Bildschirm-Annahme kann nicht starten: in { $literal1 } fehlen { $elements }. installiere die good- und base-Plugins für { $literal1 } mit deinem Paketmanager. wähle dann auf der Bildschirmseite "erneut versuchen".

linux.pair.cancel = abbrechen

linux.pair.continue = fortfahren

linux.pair.onemorestepcheckyourjournalsmarkyourjournal = noch ein Schritt: prüfe die mark deines Journals.{ $ws1 }{ $ws2 }mark deines Journals: { $spoken }{ $ws1 }{ $ws1 }dein Journal zeigt dieselbe mark in seiner Ansicht Netzwerk. sie sollte genau übereinstimmen.{ $ws1 }stimmt das mit deinem Journal überein? gib { $literal3 } oder { $literal4 } ein:{ $ws1 }

linux.pair.onemorestepcheckyourjournalsmarkyourjournal2 = noch ein Schritt: prüfe die mark deines Journals.{ $ws1 }{ $ws2 }mark deines Journals: gerade nicht verfügbar{ $ws1 }{ $ws1 }das konnte nicht überprüft werden.{ $ws1 }dieser Computer konnte die mark deines Journals nicht erkennen, deshalb gibt es nichts zum Vergleichen. { $literal3 } nur, wenn du sicher bist, dass der Link aus deinem Journal kommt.{ $ws1 }gib { $literal3 } ein, um trotzdem zu koppeln, oder { $literal4 }, um aufzuhören:{ $ws1 }

linux.pair.pairingcancellednothingthiscomputerhaskeptwen = Kopplung abgebrochen. nichts, was dieser Computer behalten hat, ist über diesen Link in dieses Journal gegangen. hol einen neuen Kopplungslink aus deinem Journal und führe die Ersteinrichtung erneut aus, wenn du so weit bist.

linux.pair.themarkwordsyougavedontmatchthejournalsma = die Wörter der mark, die du angegeben hast, stimmen nicht mit der mark des Journals überein, deshalb ist dieser Computer nicht gekoppelt, und nichts, was dieser Computer behalten hat, ist über diesen Link in dieses Journal gegangen. prüfe die Wörter, hol einen neuen Kopplungslink aus deinem Journal und führe die Ersteinrichtung erneut aus.

linux.pair.thiscomputercouldntworkoutthejournalsmarks = dieser Computer konnte die mark des Journals nicht erkennen, deshalb können die Wörter, die du angegeben hast, nicht verglichen werden. dieser Computer ist nicht gekoppelt, und nichts, was dieser Computer behalten hat, ist über diesen Link in dieses Journal gegangen. hol einen neuen Kopplungslink aus deinem Journal und führe die Ersteinrichtung in einem Terminal aus, um selbst zu entscheiden.

linux.pair.thiscomputercouldntworkoutthejournalsmarks2 = dieser Computer konnte die mark des Journals nicht erkennen, deshalb können die Wörter, die du angegeben hast, nicht verglichen werden. deine Bestätigung der mark deines Journals steht noch aus. nichts, was wartet, geht in dein Journal, bevor du sie bestätigst. führe { $literal1 } in einem Terminal aus, um selbst zu entscheiden.

linux.pair.whenyourereadyrunsolstonelinuxconfirm = wenn du so weit bist, führe aus: { $literal1 }

linux.pair.yousaidthismarkdoesntmatchtheoneyourjourna = du hast gesagt, diese mark stimmt nicht mit der überein, die dein Journal zeigt, deshalb ist dieser Computer nicht gekoppelt, und nichts, was dieser Computer behalten hat, ist über diesen Link in dieses Journal gegangen. du hast vielleicht den falschen Link eingefügt, oder etwas stimmt nicht. hol einen neuen Kopplungslink aus deinem Journal und führe die Ersteinrichtung erneut aus, oder schreib an { $literal1 }, und wir helfen.

linux.panel.couldnotreachthedesktoptocheckwhatitneeds = Desktop nicht erreichbar. Bedarf nicht geprüft

linux.panel.couldnotreachthesolstoneappx = die solstone-App war nicht erreichbar: { $reason }

linux.panel.couldnotreachthisdesktoptofindoutwhatitnee = Desktop nicht erreichbar. Einrichtung unklar.

linux.panel.donethepaneliconisinyourpanelnow = fertig. das Panel-Symbol ist jetzt in deinem Panel.

linux.panel.dontaskagain = nicht mehr fragen

linux.panel.erroractivityhelperassetsdirectorynotfound = Fehler: Verzeichnis mit Dateien des Aktivitätshelfers nicht gefunden

linux.panel.errorfailedtocopygnomeactivityhelperx = Fehler: { $literal1 }-Aktivitätshelfer konnte nicht kopiert werden: { $err }

linux.panel.errorfailedtocopykwinactivityhelperx = Fehler: { $literal1 }-Aktivitätshelfer konnte nicht kopiert werden: { $err }

linux.panel.errornoactivityhelperassetsfoundinx = Fehler: in { $source } wurden keine Dateien des Aktivitätshelfers gefunden

linux.panel.gnomegaveananswerwedonotknowx = { $literal1 } hat eine Antwort gegeben, die wir nicht kennen: { $other }

linux.panel.gnomeinstalledtheextensionbutcouldnotturnit = { $literal1 } hat die Erweiterung installiert, konnte sie aber nicht einschalten

linux.panel.gnomeissetnottoloadextensionssothepanelico = { $literal1 } ist so eingestellt, dass es keine Erweiterungen lädt, deshalb kann das Panel-Symbol auf diesem Weg nicht zurückkommen

linux.panel.gnomeneedsoneextensionbeforethepaneliconcan = { $literal1 } braucht eine Erweiterung, damit das Panel-Symbol erscheint. darüber kannst du pausieren und fortsetzen.

linux.panel.gnometooktheextensionbutthepaneliconhasnot = { $literal1 } hat die Erweiterung übernommen, aber das Panel-Symbol ist nicht erschienen. führe { $literal2 } doctor aus, um den Status zu prüfen.

linux.panel.gnometooktheextensionbutthepaneliconhasnot2 = { $literal1 } hat die Erweiterung übernommen, aber das Panel-Symbol ist noch nicht erschienen. warte kurz und führe dann aus: { $literal2 } doctor

linux.panel.gnomewillaskyoutoconfirmacceptittoaddthep = { $literal1 } fragt dich nach einer Bestätigung. bestätige, um die Panel-Symbol-Erweiterung hinzuzufügen.

linux.panel.gnomewouldnotturntheextensionon = { $literal1 } hat die Erweiterung nicht eingeschaltet

linux.panel.installedactivityhelperassetstouserdatadirect = Dateien des Aktivitätshelfers in den Benutzerdatenverzeichnissen installiert.

linux.panel.logoutandbackinthenrunthisagain = melde dich ab und wieder an und führe das dann erneut aus.

linux.panel.nochangeyoucanrunthisagainanytime = keine Änderung. du kannst das jederzeit erneut ausführen.

linux.panel.noinstalledappindicatorextensiontoturnon = keine installierte appindicator-Erweiterung zum Einschalten

linux.panel.noteyoumustexplicitlyenabletheextensionorscr = Hinweis: du musst die Erweiterung oder das Skript in deiner Desktop-Sitzung ausdrücklich aktivieren.

linux.panel.nothingherecansetupapanelicononthisdesktop = hier lässt sich kein Panel-Symbol einrichten.

linux.panel.nothingtodo = nichts zu tun.

linux.panel.nothingtosetuphere = hier ist nichts einzurichten.

linux.panel.notnow = nicht jetzt

linux.panel.notrunning = die solstone-App läuft nicht, deshalb gibt es nichts zu pausieren oder fortzusetzen.

linux.panel.pausedrunsolstonelinuxresumewhenyouwantitba = pausiert. führe zum Fortsetzen { $literal1 } resume aus.

linux.panel.setitup = einrichten

linux.panel.solstoneapp = solstone-App

linux.panel.thedownloadedextensioncouldnotbeunpacked = die heruntergeladene Erweiterung konnte nicht entpackt werden

linux.panel.theextensioncouldnotbedownloadedcheckthenetw = die Erweiterung konnte nicht heruntergeladen werden; prüfe die Netzwerkverbindung

linux.panel.thegnomeextensionisalreadyonifthepanelicon = die { $literal1 }-Erweiterung ist schon an. wenn das Panel-Symbol noch fehlt, melde dich ab und wieder an.

linux.panel.thegnomeextensionisinstalledbutturnedoffturn = die { $literal1 }-Erweiterung ist installiert, aber aus. sie wird jetzt eingeschaltet.

linux.panel.thepaneliconextensionisinstalledbutgnomehas = die Panel-Symbol-Erweiterung ist installiert, aber { $literal1 } hat sie noch nicht übernommen.

linux.panel.thepaneliconextensionisinstalledlogoutandba = die Panel-Symbol-Erweiterung ist installiert. melde dich ab und wieder an und führe dann { $literal1 } erneut aus.

linux.panel.thepaneliconisalreadyavailableonthisdesktop = das Panel-Symbol ist hier schon verfügbar.

linux.panel.thepaneliconisnotsetupx = das Panel-Symbol ist nicht eingerichtet: { $reason }

linux.panel.thepaneliconisreadypauseandresumeareinthe = das Panel-Symbol ist bereit. Pausieren und Fortsetzen sind jetzt im Panel.

linux.panel.thesolstoneappisnotrunningsothereisnothing = die solstone-App läuft nicht, deshalb gibt es nichts zu pausieren oder fortzusetzen.

linux.panel.thisdesktopdoesnotallowextensionstobeinstall = dieser Desktop erlaubt keine Erweiterungen.

linux.panelicon.resumed = fortgesetzt.

linux.screenshots.bringcount = { $count ->
    [one] 1 Bildschirmfoto hereinholen
   *[other] { $formatted } Bildschirmfotos hereinholen
}

linux.screenshots.refusedcount = { $count ->
    [one] 1 Bildschirmfoto kann nicht hereinkommen, deshalb bleibt es im Ordner.
   *[other] { $formatted } Bildschirmfotos können nicht hereinkommen, deshalb bleiben sie im Ordner.
}

linux.screenshots.total = { $count ->
    [one] 1 Bildschirmfoto
   *[other] { $formatted } Bildschirmfotos
}

linux.screenshots.unreadablecount = { $count ->
    [one] 1 Bildschirmfoto konnte nicht gelesen werden.
   *[other] { $formatted } Bildschirmfotos konnten nicht gelesen werden.
}

linux.service.currentexecutablehasnoparentdirectory = aktuelle Programmdatei ohne übergeordnetes Verzeichnis

linux.service.errorremovingxx = Fehler beim Entfernen von { $value1 }: { $error }

linux.service.errorwritingservicefilesx = Fehler beim Schreiben der Dienstdateien: { $error }

linux.service.homeisnotsetcannotlocateuserservicefiles = HOME ist nicht gesetzt. die Dateien des Benutzerdienstes sind nicht zu finden

linux.service.invalidservicepid = ungültige Dienst-PID

linux.service.removed = Entfernt: { $value1 }

linux.service.servicepidunavailable = Dienst-PID nicht verfügbar

linux.service.servicerestartfailedx = Dienstneustart fehlgeschlagen: { $error }

linux.service.systemctlcouldnotrestartsolstonelinuxservicex = systemctl konnte { $literal1 }.service nicht neu starten:{ $ws2 }{ $value1 }

linux.service.systemctlnotfound = systemctl nicht gefunden

linux.service.systemctlstopfailed = systemctl stop fehlgeschlagen

linux.service.warningcouldnotremoveerror = Warnung: { $value1 } konnte nicht entfernt werden: { $error }

linux.service.warningcouldnotremoveeverybrowserregistration = Warnung: nicht jede Browser-Registrierung konnte entfernt werden: { $error }

linux.service.warningcouldnotwriteeverybrowserregistrationx = Warnung: nicht jede Browser-Registrierung konnte geschrieben werden: { $error }

linux.service.warningsystemctlenablenowfailedrunsystemctlus = Warnung: systemctl enable --now ist fehlgeschlagen; führe '{ $literal1 }' aus, um den Fehler anzusehen

linux.service.warningsystemctlenablenowfailedxrunsystemctl = Warnung: systemctl enable --now ist fehlgeschlagen: { $error }; führe '{ $literal1 }' aus, sobald systemd verfügbar ist

linux.service.warningsystemctlstartfailedrunsystemctluserst = Warnung: systemctl start ist fehlgeschlagen; führe '{ $literal1 }' aus, um den Fehler anzusehen

linux.service.warningsystemctlstartfailedxrunsystemctluser = Warnung: systemctl start ist fehlgeschlagen: { $error }; führe '{ $literal1 }' aus, sobald systemd verfügbar ist

linux.service.warningsystemctlxfailedrunsystemctluserxtoi = Warnung: systemctl { $operation } ist fehlgeschlagen; führe '{ $literal1 } { $operation }' aus, um den Fehler anzusehen

linux.service.warningsystemctlxfailedxrunsystemctluserxaf = Warnung: systemctl { $operation } ist fehlgeschlagen: { $error }; führe '{ $literal1 } { $operation }' aus, sobald systemd verfügbar ist

linux.service.wrotex = Geschrieben: { $value1 }

linux.shared.cli.versionlastknown = { $value1 } (zuletzt bekannt)

linux.shared.copy.connected = verbunden

linux.shared.copy.status = Status

linux.shared.copy.yourjournalshowsthissamemarkinitsnetworkapp = dein Journal zeigt dieselbe mark in seiner Ansicht Netzwerk. sie sollte genau übereinstimmen.

linux.shared.health.unknown = unbekannt

linux.shared.pair.confirmcantaskyouaboutyourjournalsmarkhere = confirm kann dich hier nicht nach der mark deines Journals fragen. führe es in einem Terminal aus oder gib die zwei Wörter der mark mit --mark "word word" an.

linux.shared.pair.couldntverify = das konnte nicht überprüft werden.

linux.shared.pair.doesthismatchyourjournaltypeyesorno = stimmt das mit deinem Journal überein? gib { $literal1 } oder { $literal2 } ein:{ $ws3 }

linux.shared.pair.givethetwowordsofyourjournalsmarklikemark = gib die zwei Wörter der mark deines Journals an, zum Beispiel so: { $literal1 }.

linux.shared.pair.notpaired = nicht gekoppelt.

linux.shared.pair.setupcantaskyouaboutyourjournalsmarkherer = setup kann dich hier nicht nach der mark deines Journals fragen. führe es in einem Terminal aus oder gib die zwei Wörter der mark mit --mark "word word" an.

linux.shared.pair.thetwowordsofthemarkyourjournalsnetworkapp = die zwei Wörter der mark, die die Ansicht Netzwerk deines Journals zeigt. nötig, wenn die Abfrage im Terminal nicht möglich ist.

linux.shared.pair.typecontinuetopairanywayorcanceltostop = gib { $literal1 } ein, um trotzdem zu koppeln, oder { $literal2 }, um aufzuhören:{ $ws3 }

linux.shared.pair.waitingforyoutoconfirmyourjournalsmarknothi = deine Bestätigung der mark deines Journals steht noch aus. bis dahin kommt nichts von dem, was noch wartet, in dein Journal.

linux.shared.pair.yourjournalsmarkisalreadyconfirmednothingto = die mark deines Journals ist schon bestätigt. nichts zu tun.

linux.shared.tray.offline = offline

linux.sharedsources.also = auch auf

linux.sharedsources.cli = Obsidian: { $state }

linux.sharedsources.many = von { $count } anderen Geräten

linux.sharedsources.one = von einem anderen Gerät

linux.sharedsources.pair = { $first } · { $second }

linux.shell.activitystillon = Desktop-Aktivität ist noch an.

linux.shell.afternoon = guten Tag

linux.shell.amountsince = { $total }, seit { $date }

linux.shell.attention = braucht Aufmerksamkeit

linux.shell.browserunavailable = Browserseiten: Start gerade nicht möglich.

linux.shell.checking = wird geprüft…

linux.shell.evening = guten Abend

linux.shell.hourcount = { $count ->
    [one] { $display } Stunde
   *[other] { $display } Stunden
}

linux.shell.hoursago = { $count ->
    [one] vor { $display } Stunde
   *[other] vor { $display } Stunden
}

linux.shell.intakeunreadable = die Angabe, wie viel entgegengenommen wurde, konnte nicht gelesen werden.

linux.shell.itemcount = { $count ->
    [one] { $display } Element
   *[other] { $display } Elemente
}

linux.shell.lessthanminute = weniger als eine Minute

linux.shell.lessthanminuteleft = pausiert, weniger als eine Minute übrig

linux.shell.minutecount = { $count ->
    [one] { $display } Minute
   *[other] { $display } Minuten
}

linux.shell.minutesago = vor { $minutes } min

linux.shell.month.april = April

linux.shell.month.august = August

linux.shell.month.december = Dezember

linux.shell.month.february = Februar

linux.shell.month.january = Januar

linux.shell.month.july = Juli

linux.shell.month.june = Juni

linux.shell.month.march = März

linux.shell.month.may = Mai

linux.shell.month.november = November

linux.shell.month.october = Oktober

linux.shell.month.september = September

linux.shell.monthday = { $day }. { $month }

linux.shell.monthdayyear = { $day }. { $month } { $year }

linux.shell.morning = guten Morgen

linux.shell.notecount = { $count ->
    [one] { $display } Notiz
   *[other] { $display } Notizen
}

linux.shell.pagecount = { $count ->
    [one] { $display } Seite
   *[other] { $display } Seiten
}

linux.shell.readytosetup = bereit zum Einrichten

linux.shell.screenmissingplugin = ein { $literal1 }-Plugin fehlt.

linux.shell.screensharingnotallowed = Bildschirmfreigabe war nicht erlaubt.

linux.shell.screenshotcount = { $count ->
    [one] { $display } Bildschirmfoto
   *[other] { $display } Bildschirmfotos
}

linux.shell.screenstartfailed = Bildschirm-Annahme konnte nicht starten.

linux.shell.settingup = wird eingerichtet

linux.shell.terminalunavailable = Terminal-Sitzungen können gerade nicht starten.

linux.shell.tileneedsattention = { $source } braucht Aufmerksamkeit

linux.shell.untilresume = pausiert bis zum Fortsetzen

linux.shell.withaudio = mit Ton

linux.shell.withaudioactivity = mit Ton und Desktop-Aktivität

linux.shell.yesterday = gestern

linux.state.stoppedbyanerrorrestarting = durch einen Fehler gestoppt, wird neu gestartet

linux.state.terminalisoff = Terminal ist aus

linux.state.tmuxnotfound = { $literal1 } nicht gefunden

linux.state.waitingsolstonefortmuxisstillinstalled = wartet: solstone für { $literal1 } ist noch installiert. schalte das Terminal in der App ein oder führe `{ $literal2 } terminal on` aus, um es herüberzunehmen

linux.status.browsernobrowserconnected = Browser: kein Browser verbunden

linux.status.browserthesolstoneappisnotrunning = Browser: die solstone-App läuft nicht

linux.status.pausedsononewpagesaretaken = { $ws1 }pausiert, deshalb werden keine neuen Seiten entgegengenommen

linux.status.theroomforbrowserpagesonthis = { $ws1 }auf diesem Computer ist der Platz für Browserseiten voll. neue Seiten werden erst entgegengenommen, wenn einige in deinem Journal angekommen sind

linux.sync.checkingjournal = Journal wird geprüft...

linux.sync.checkingx = { $day } wird geprüft...

linux.sync.probefailednextinxs = { $count ->
    [one] Prüfung fehlgeschlagen, nächste in { $count } Sekunde
   *[other] Prüfung fehlgeschlagen, nächste in { $count } Sekunden
}

linux.sync.probingjournal = Journal wird geprüft...

linux.sync.syncing = wird abgeglichen...

linux.sync.uploadingx = { $segment-key } wird hochgeladen

linux.sync.xsuntilprobe = { $count ->
    [one] { $count } Sekunde bis zur Prüfung
   *[other] { $count } Sekunden bis zur Prüfung
}

linux.synchealth.ifyourecentlyresetjournal = wenn du dein Journal kürzlich zurückgesetzt hast, kopple dieses Gerät erneut.

linux.synchealth.thisislesscertainthan = das lässt sich weniger sicher sagen als bei einer direkten Verbindung.

linux.terminal.control.bringold = was wartet, wird übernommen

linux.terminal.control.confirmationsolstoneappisnt = { $confirmation } die solstone-App läuft nicht; das gilt, sobald sie startet.

linux.terminal.control.couldnotmovesolstonetmux = solstone für { $literal1 } konnte nicht hereingeholt werden: { $error }

linux.terminal.control.couldnotreachsolstoneapp = die solstone-App war nicht erreichbar: { $error }

linux.terminal.control.couldnotrecordmoveyet = das Verschieben konnte noch nicht festgehalten werden: { $error }

linux.terminal.control.couldnotsavethaterror = das konnte nicht gespeichert werden: { $error }

linux.terminal.control.ignoredsettingkey = { $ws1 }Einstellung übergangen: { $key }

linux.terminal.control.isoff = Terminal ist aus.

linux.terminal.control.ison = Terminal ist an.

linux.terminal.control.morethanoneoldpairing = { $ws1 }mehr als eine alte Kopplung: { $value1 }

linux.terminal.control.moving = solstone für tmux wird in die solstone-App verschoben.

linux.terminal.control.movingsolstonetmuxneedsok = das Hereinholen von solstone für { $literal1 } braucht dein OK. führe das in einem Terminal aus oder füge --yes zu `terminal adopt-{ $literal1 }` hinzu.

linux.terminal.control.movingsolstonetmuxphase = { $ws1 }solstone für { $literal2 } wird in die solstone-App verschoben: { $phase }

linux.terminal.control.newterminalhistoryfromhere = { $ws1 }neuer Terminal-Verlauf ab hier, und was schon in deinem Journal ist, bleibt ({ $reason })

linux.terminal.control.nosolstonetmuxmove = kein solstone für { $literal1 } zum Hereinholen.

linux.terminal.control.problem = { $ws1 }Problem: { $value1 }

linux.terminal.control.recordmovingsolstonetmuxcan = der Datensatz zum Verschieben von solstone für { $literal1 } kann nicht gelesen werden: { $value1 }. bitte wende dich an den Support, und lösche ihn nicht.

linux.terminal.control.screenaudiorestartappafter = Bildschirm und Ton: starte die App neu, nachdem du dich hier am Desktop angemeldet hast

linux.terminal.control.screenisoff = Bildschirm, Audio und Desktop-Aktivität sind aus.

linux.terminal.control.screenison = Bildschirm, Audio und Desktop-Aktivität sind an.

linux.terminal.control.screenoffstatus = Bildschirm, Audio und Desktop-Aktivität: aus

linux.terminal.control.solstoneappdidnotanswer = die solstone-App hat nicht rechtzeitig geantwortet; versuch es gleich noch einmal

linux.terminal.control.solstoneappdidnotanswer2 = die solstone-App hat nicht geantwortet, deshalb hat sich nichts geändert; versuch es gleich noch einmal.

linux.terminal.control.solstoneappisstartingtry = die solstone-App startet; versuch es gleich noch einmal.

linux.terminal.control.solstoneappisstillmoving = die solstone-App holt solstone für { $literal1 } noch herein; es wird von selbst fertig.

linux.terminal.control.solstoneappneedsrestartingbefore = die solstone-App muss neu starten, bevor sie solstone für { $literal1 } hereinholen kann.

linux.terminal.control.solstonetmuxhasalreadymoved = solstone für { $literal1 } ist schon hereingeholt.

linux.terminal.control.solstonetmuxhasmoved = solstone für { $literal1 } ist hereingeholt.

linux.terminal.control.solstonetmuxhasmovedsolstone = solstone für { $literal1 } ist hereingeholt. die solstone-App macht den Rest, sobald sie startet.

linux.terminal.control.solstonetmuxisstillinstalled = solstone für { $literal1 } ist auf diesem Computer noch installiert, deshalb bleibt das Terminal vorerst aus

linux.terminal.control.stopold = alte App wird beendet

linux.terminal.control.thismovessolstonetmuxinto = das übernimmt solstone für { $literal1 } in diese App. die bisherige App wird dauerhaft beendet. was dort noch wartet, geht über diese App in dein Journal. was nicht übertragen werden kann, bleibt auf diesem Computer. falls diese App noch nicht gekoppelt ist, koppelt sie sich mit dem Journal, das solstone für { $literal1 } nutzt. jetzt übernehmen? [y/N]

linux.terminal.control.tmux = { $ws1 }{ $literal2 }: { $value1 }

linux.terminal.control.waitinganswer = { $ws1 }wartet: { $answer }

linux.terminal.malformedcommand = fehlerhafter Befehl

linux.terminal.state.stoppedbyerrorrestartingerror = durch einen Fehler gestoppt, wird neu gestartet: { $error }

linux.terminal.takeover.couldnotremoveerror = { $value1 } konnte nicht entfernt werden: { $error }

linux.terminal.takeover.isnotsolstonetmuxservice = { $value1 } ist nicht der Dienst von solstone für { $literal1 }, deshalb wurde nichts geändert.

linux.terminal.takeoverrunner.couldnotsaveterminalsettings = die Terminal-Einstellungen konnten nicht gespeichert werden: { $error }

linux.terminal.takeoverrunner.couldnotturnterminalerror = das Terminal konnte nicht eingeschaltet werden: { $error }

linux.terminal.warning = Warnung: { $detail }

linux.tray.aboutsolstone = über solstone

linux.tray.cachexmb = Cache: { $value1 } MB

linux.tray.cantcheckwhichsessionisinfront = es lässt sich nicht prüfen, welche Sitzung am Bildschirm aktiv ist

linux.tray.cantreachyourdesktop = Desktop nicht erreichbar

linux.tray.connectedallcaughtup = verbunden · alles auf dem neuesten Stand

linux.tray.idlescreeninactive = Leerlauf (Bildschirm inaktiv)

linux.tray.n15minutes = 15 Minuten

linux.tray.n1hour = 1 Stunde

linux.tray.n30minutes = 30 Minuten

linux.tray.notpaired = nicht gekoppelt

linux.tray.notrunning = läuft nicht

linux.tray.openjournal = Journal öffnen

linux.tray.opensettings = Einstellungen öffnen

linux.tray.pausedxmremaining = { $count ->
    [one] pausiert (noch { $count } Minute)
   *[other] pausiert (noch { $count } Minuten)
}

linux.tray.quitsolstone = solstone beenden

linux.tray.resume = fortsetzen

linux.tray.resumexmremaining = { $count ->
    [one] fortsetzen (noch { $count } Minute)
   *[other] fortsetzen (noch { $count } Minuten)
}

linux.tray.screenintakecantstart = Bildschirm-Annahme kann nicht starten

linux.tray.screenintakecouldntstart = Bildschirm-Annahme konnte nicht starten

linux.tray.screenneedsattention = Bildschirm braucht Aufmerksamkeit

linux.tray.screensharingnotallowed = Bildschirmfreigabe war nicht erlaubt

linux.tray.tooltip = { $status }{ $break }{ $health }

linux.tray.untiliresume = bis zum Fortsetzen

linux.tray.waitingforscreenintake = wartet auf die Bildschirm-Annahme

linux.tray.waitingforyourdesktop = wartet auf den Desktop

linux.tray.waitingnoneofyoursessionsisinfront = wartet (keine deiner Sitzungen ist am Bildschirm aktiv)

linux.tray.waitingyoursessionisntinfront = wartet (deine Sitzung ist nicht am Bildschirm aktiv)

linux.ui.terminalterminalstatus = Terminal: { $terminal-status }

linux.window.addmore = mehr hinzufügen

linux.window.allcaughtup = alles auf dem neuesten Stand

linux.window.brightharbor = bright · harbor

linux.window.browsers = Browser

linux.window.browsersbreath = auf den Websites, die du erlaubst, nimmt die solstone-Erweiterung den Text und das grobe Layout der Seite entgegen, und alles davon geht in dein Journal.

linux.window.browsersgap = Seiten kommen von der solstone-Erweiterung. hier gibt es keinen Schalter dafür.

linux.window.cancel = abbrechen

linux.window.checkingyourjournal = dein Journal wird geprüft.

linux.window.choosefiles = Dateien wählen…

linux.window.choosenewdownloadname = wähle einen neuen Namen, um die vorhandene Datei zu behalten

linux.window.close = schließen

linux.window.connectajournal = Journal verbinden

linux.window.connected = verbunden

linux.window.connection = Verbindung

linux.window.everythinginyourjournal = alles ist in deinem Journal

linux.window.files = Dateien

linux.window.foregroundtitleurlidle = { $route }; Vordergrund { $foreground }; Titel { $title }; Adresse { $url }; Leerlauf { $idle }

linux.window.goesalongwithit = gehört zum Bildschirm

linux.window.help = Hilfe

linux.window.home = ‹ Start

linux.window.home.vcb176487 = Start

linux.window.import = Import

linux.window.keptonthiscomputer = auf diesem Computer behalten

linux.window.kilobytes = { $size } KB

linux.window.lastreached = zuletzt erreicht

linux.window.lasttakenin = zuletzt entgegengenommen

linux.window.leftout = ausgelassen

linux.window.megabytes = { $size } MB

linux.window.nothingyet = noch nichts

linux.window.notpaired = nicht gekoppelt

linux.window.obsidian = { $literal1 }

linux.window.offsub = schalte es jederzeit ein.

linux.window.ok = ok

linux.window.onthisdevice = auf diesem Gerät

linux.window.pause = pausieren ▾

linux.window.recent = kürzlich hinzugefügt

linux.window.remove = entfernen

linux.window.remove.vf022f0fa = { $value1 } entfernen?

linux.window.resume = fortsetzen

linux.window.screen = Bildschirm

linux.window.screenaudioandactivitystillon = Ton und Desktop-Aktivität sind noch an.

linux.window.screenaudiostillon = Ton ist noch an.

linux.window.screenbreath = die solstone-App nimmt für dein Journal entgegen, was auf deinem Bildschirm ist. Desktop-Aktivität startet mit Bildschirm, außer du schaltest sie unten aus.

linux.window.screenloginunavailable = es lässt sich nicht prüfen, welche Sitzung am Bildschirm aktiv ist.

linux.window.screenmissingelements = die Bildschirm-Annahme kann nicht starten: in { $literal1 } fehlen { $elements }. installiere die { $literal2 }-, good- und base-Plugins für { $literal1 } mit deinem Paketmanager. wähle dann "erneut versuchen".

linux.window.screenmissingelementsx11 = die Bildschirm-Annahme kann nicht starten: in { $literal1 } fehlen { $elements }. installiere die good- und base-Plugins für { $literal1 } mit deinem Paketmanager. wähle dann "erneut versuchen".

linux.window.screenretrying = die Bildschirm-Annahme ist beim ersten Versuch nicht gestartet. der Versuch wird gleich wiederholt.

linux.window.screensharingnotallowed = Bildschirmfreigabe war nicht erlaubt. wähle "erneut versuchen", um deinen Bildschirm zu teilen, oder schalte Bildschirm aus, um die Desktop-Aktivität zu stoppen.

linux.window.screensound = zum Ton gehört, was dein Mikrofon liefert und was dieser Computer abspielt. ist eins nicht verfügbar, kommt das andere trotzdem herein.

linux.window.screenstartfailed = Bildschirm-Annahme konnte nicht starten.

linux.window.screenunreachable = dein Desktop ist nicht erreichbar.

linux.window.screenwaiting = wartet darauf, den Bildschirm entgegenzunehmen.

linux.window.sidebar = Seitenleiste

linux.window.sofar = bisher

linux.window.somethingyouwereaddingdidntfinish = etwas wurde nicht ganz gespeichert. füge es erneut hinzu.

linux.window.sources = Quellen

linux.window.status = Status

linux.window.status.vaff1290e = ‹ Status

linux.window.technicaldetails = technische Details

linux.window.terminal = Terminal


linux.window.thecopyisalreadygonesothis = die Kopie ist schon weg, also wird sie nur von hier entfernt.

linux.window.thiscomputer = dieser Computer

linux.window.thisremovesthecopyonthisdevice = das entfernt die Kopie auf diesem Gerät. dein Journal kann die Kopie, die es bereits hat, noch importieren.

linux.window.thisremovesthecopyonthisdevice.v558a0c4f = das entfernt die Kopie auf diesem Gerät, also erreicht sie dein Journal nicht.

linux.window.trying = wird versucht…

linux.window.trynow = jetzt versuchen

linux.window.updates = Aktualisierungen

linux.window.yourjournal = dein Journal

linux.window.yourjournal.vc43fd4d5 = dein · Journal

linux.home.tile.a11y.hint = öffnet diese Kachel
linux.home.tile.a11y.kind = Kachel
linux.home.tile.a11y.moved = auf { $position } von { $count } verschoben
linux.home.tile.menu.earlier = nach vorn verschieben
linux.home.tile.menu.later = nach hinten verschieben
linux.home.tile.menu.unpin = von Start entfernen
linux.home.tile.offline = öffnet sich bei Verbindung
linux.home.tile.origin.agent = von { $agent }
linux.home.tile.origin.file = aus einer Datei hinzugefügt
linux.home.tile.origin.record = von @{ $handle }
linux.home.tile.origin.record.nohandle = eine öffentliche Kachel

linux.folders.photos.chooseinjournal = wählen, was hereinkommt

linux.folders.photos.chooseolderinjournal = ältere Fotos in deinem Journal wählen

linux.folders.photos.exportgeneric = das sieht nach einem Fotoexport aus. öffne dein Journal für Details.

linux.folders.photos.exporttakeout = das sieht nach einem Google Takeout-Export aus. öffne dein Journal für Details.

linux.folders.photos.futureonlynote = gilt für neue Fotos ab jetzt. ältere Fotos bleiben, wie sie sind, außer du prüfst sie, um sie in deinem Journal auszuwählen.

linux.folders.photos.heading = Fotos in diesem Ordner

linux.folders.photos.interpretation = was für ein Ordner das ist

linux.folders.photos.interpretationnote = bei persönlichen Fotosammlungen wählt dein Journal aus datierten Fotos in diesem Ordner. bei gemischten Ordnern werden Fotos ausgelassen, außer sie haben ein Datum und eine positive Bewertung, Bildunterschrift oder Stichwörter, oder du beziehst sie in deinem Journal ein.

linux.folders.photos.keeporiginals = Original-Fotodateien behalten

linux.folders.photos.keeporiginalsnote = standardmäßig kommen kleine Kopien ausgewählter Fotos herein. wenn du das einschaltest, bleiben ab jetzt bei neu ausgewählten Fotos die Originaldateien erhalten (bis 64 MB in unterstützten Formaten). Fotos, die schon in deinem Journal sind, bleiben, wie sie sind.

linux.folders.photos.mixed = gemischter Ordner

linux.folders.photos.openjournal = in deinem Journal öffnen

linux.folders.photos.personal = persönliche Fotosammlung

linux.folders.photos.scanolder = ältere Fotos prüfen

linux.folders.photos.setupintro = die solstone-App prüft zuerst Fotodetails, damit dein Journal zählen kann, was hier liegt. neue passende Fotos kommen ab jetzt herein, und ältere Fotos bleiben, wie sie sind, bis du in deinem Journal wählst, wie weit zurück.

linux.folders.photos.spanactivityonly = dieser Zeitraum gilt für alles andere in diesem Ordner. ältere Fotos bleiben, wie sie sind.

linux.folders.photos.status =
    { $count ->
        [one] { $inJournal } von { $selected } ausgewähltem Foto in deinem Journal
       *[other] { $inJournal } von { $selected } ausgewählten Fotos in deinem Journal
    }

linux.folders.photos.statuschoose = Prüfung fertig. öffne dein Journal, um die Anzahl zu sehen und zu wählen, was hereinkommt.

linux.folders.photos.statusinjournal =
    { $count ->
        [one] { $display } Foto in deinem Journal
       *[other] { $display } Fotos in deinem Journal
    }

linux.folders.photos.statusnewonlyolder = wartet auf neue Fotos. öffne dein Journal, um die Anzahl zu sehen und ältere Fotos zu wählen.

linux.folders.photos.statusnone = noch keine Fotos ausgewählt.

linux.folders.photos.statusolderscanned = ältere Fotos geprüft. öffne dein Journal, um die Anzahl zu sehen und zu wählen, wie weit zurück.

linux.folders.photos.statusoriginals =
    { $count ->
        [one] { $display } Originaldatei ausgewählt
       *[other] { $display } Originaldateien ausgewählt
    }

linux.folders.photos.statuspaused = Fotoauswahl ist pausiert. es kommen keine Fotos herein.

linux.folders.photos.statusscanning = Fotodetails werden geprüft… während der Prüfung kommen keine Fotos herein.

linux.folders.photos.statusscanpaused = Fotoprüfung pausiert. setze sie fort, um die Prüfung der Details abzuschließen.

linux.folders.photos.statusundated =
    { $count ->
        [one] { $display } Foto ohne Aufnahmedatum. in deinem Journal prüfen.
       *[other] { $display } Fotos ohne Aufnahmedatum. in deinem Journal prüfen.
    }

linux.folders.photos.statuswaitingnew = wartet auf neue Fotos.

linux.folders.photos.unavailablecount =
    { $count ->
        [one] { $display } Foto nicht verfügbar
       *[other] { $display } Fotos nicht verfügbar
    }

linux.folders.photos.useselection = Fotos mit deinem Journal wählen

linux.folders.photos.useselectionoff = vorhandene Fotos bleiben, wie sie sind. das Einschalten gilt nur für neue Fotos ab jetzt.

linux.folders.photos.useselectionon = die solstone-App liest Fotodetails, damit dein Journal wählen kann, welche Fotos hereinkommen, bevor die App ganze Dateien liest.

linux.folders.photos.waitingdevice =
    { $count ->
        [one] { $display } Foto wartet auf diesem Computer
       *[other] { $display } Fotos warten auf diesem Computer
    }

linux.import.discovery.a11ydismiss = { $name } verwerfen

linux.import.discovery.a11yimport = { $name } importieren

linux.import.discovery.a11yrecover = { $name } wieder anzeigen

linux.import.discovery.a11yreveal = { $name } in Dateien zeigen

linux.import.discovery.actioncancel = abbrechen

linux.import.discovery.actioncheckagain = erneut prüfen

linux.import.discovery.actioncheckanother = anderen Ordner prüfen…

linux.import.discovery.actioncheckdefault = { $folder } prüfen

linux.import.discovery.actionchecknow = jetzt prüfen

linux.import.discovery.actionchooseanother = anderen Ordner wählen…

linux.import.discovery.actionchoosefolder = Ordner wählen…

linux.import.discovery.actionchooselocal = lokalen Ordner wählen…

linux.import.discovery.actionclose = Ergebnisse schließen

linux.import.discovery.actiondismiss = verwerfen

linux.import.discovery.actionimport = importieren…

linux.import.discovery.actionreveal = in Dateien zeigen

linux.import.discovery.actionshowagain = wieder anzeigen

linux.import.discovery.actionswitchrepeat = wiederholte Prüfungen auf { $folder } umstellen

linux.import.discovery.actiontryagain = erneut versuchen

linux.import.discovery.actionturnoff = ausschalten

linux.import.discovery.alldismissed = alle Vorschläge aus dieser Prüfung wurden verworfen.

linux.import.discovery.cancelled = Prüfung abgebrochen.

linux.import.discovery.checkedheader = { $folder } geprüft · { $when }

linux.import.discovery.checkingdetail = Dateinamen und lokale ZIP-Dateilisten werden gelesen.

linux.import.discovery.checkingfolder = { $folder } wird geprüft…

linux.import.discovery.confirmbtnentire = gesamte Datei importieren

linux.import.discovery.confirmbtnfile = Datei importieren

linux.import.discovery.confirmbtnleave = hier lassen

linux.import.discovery.confirmdestination = Ziel

linux.import.discovery.confirmhealthsized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal. dein Journal hält sie eine Stunde lang bereit, damit du sie vor dem Hinzufügen prüfen und bestätigen kannst, und entfernt die hochgeladene Kopie automatisch, sobald der Vorgang endet.

linux.import.discovery.confirmhealthunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal. dein Journal hält sie eine Stunde lang bereit, damit du sie vor dem Hinzufügen prüfen und bestätigen kannst, und entfernt die hochgeladene Kopie automatisch, sobald der Vorgang endet.

linux.import.discovery.confirmmixedbloggersized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Blogger übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

linux.import.discovery.confirmmixedbloggerunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Blogger übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

linux.import.discovery.confirmmixedgeminisized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Gemini-Aktivitäten übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch, außer "Originale behalten" ist für Gemini in deinem Journal eingeschaltet.

linux.import.discovery.confirmmixedgeminiunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Gemini-Aktivitäten übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch, außer "Originale behalten" ist für Gemini in deinem Journal eingeschaltet.

linux.import.discovery.confirmmixedkeepbloggersized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Google Keep und Blogger übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

linux.import.discovery.confirmmixedkeepbloggerunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Google Keep und Blogger übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

linux.import.discovery.confirmmixedkeepsized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Google Keep übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

linux.import.discovery.confirmmixedkeepunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, auch wenn dieser Import nur Google Keep übernimmt. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

linux.import.discovery.confirmregularautoremovesized = diese Datei ({ $size }) geht zur Importverarbeitung an dein Journal. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

linux.import.discovery.confirmregularautoremoveunsized = diese Datei geht zur Importverarbeitung an dein Journal. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch.

linux.import.discovery.confirmregularkeepablesized = diese Datei ({ $size }) geht zur Importverarbeitung an dein Journal. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch, außer "Originale behalten" ist für dieses Format in deinem Journal eingeschaltet.

linux.import.discovery.confirmregularkeepableunsized = diese Datei geht zur Importverarbeitung an dein Journal. dein Journal prüft sie und entfernt die hochgeladene Kopie nach dem Import automatisch, außer "Originale behalten" ist für dieses Format in deinem Journal eingeschaltet.

linux.import.discovery.defermark = bestätige die mark deines Journals, bevor du nach Exporten suchst. du kannst Dateien weiterhin manuell wählen.

linux.import.discovery.deferoffline = dein Journal ist gerade nicht erreichbar, daher kann diese App nicht prüfen, welche Exportformate es unterstützt. wähle Dateien manuell oder versuch es noch einmal, sobald eine Verbindung besteht.

linux.import.discovery.deferunpaired = verbinde ein Journal, um hier Exporte zu finden. dein Journal teilt dieser App mit, welche Formate es unterstützt. du kannst Dateien weiterhin manuell wählen.

linux.import.discovery.deferunsupported = aktualisiere dein Journal, um hier unterstützte Exporte zu finden. du kannst Dateien weiterhin manuell wählen.

linux.import.discovery.detailsb1 = sieht sich nur Dateien direkt im gewählten Ordner und die Dateilisten in lokalen ZIP-Dateien dort an.

linux.import.discovery.detailsb2 = liest niemals Inhalte von Einträgen, entpackt keine Archive und sendet keine Dateinamen, Pfade oder Treffer von diesem Computer weg.

linux.import.discovery.detailsb3 = überspringt reine Cloud-Platzhalter, laufende Downloads, versteckte Dateien, Links sowie verschlüsselte oder unlesbare Archive.

linux.import.discovery.detailsb4 = bleibt getrennt von deinen abgeglichenen Ordnern; das Ausschalten der Prüfung lässt sie unverändert.

linux.import.discovery.detailstoggle = was die Prüfung ansieht

linux.import.discovery.dismissedtoggle = verworfen ({ $count })

linux.import.discovery.emptyclean = keine unterstützten Exporte in { $folder } gefunden.

linux.import.discovery.emptypartial = keine unterstützten Exporte in { $folder } gefunden, einige Elemente konnten jedoch nicht geprüft werden.

linux.import.discovery.heading = Exporte finden

linux.import.discovery.issueaccess = die solstone-App konnte dieses Element nicht öffnen. prüfe die Ordnerberechtigungen oder wähle einen anderen Ordner.

linux.import.discovery.issuechanged = dieses Element hat sich seit der letzten Prüfung geändert. prüfe die aktualisierten Angaben und wähle es erneut.

linux.import.discovery.issuefailed = dieses Element konnte nicht für den Import vorbereitet werden. prüfe erneut und versuche es noch einmal.

linux.import.discovery.issuegone = dieses Element ist nicht mehr in { $folder }. prüfe erneut, um die Liste zu aktualisieren.

linux.import.discovery.issueunavailable = dein Journal konnte für diesen Import nicht bestätigt werden. prüfe die Verbindung zu deinem Journal und versuch es noch einmal.

linux.import.discovery.kindblogger = möglicher Blogger-Export

linux.import.discovery.kindchat = möglicher Chat-Export

linux.import.discovery.kindenex = möglicher Evernote-Export

linux.import.discovery.kindgemini = möglicher Gemini-Aktivitäten-Export

linux.import.discovery.kindhealth = möglicher Apple-Health-Export

linux.import.discovery.kindjournal = möglicher Apple-Journal-Export

linux.import.discovery.kindkeep = möglicher Google-Keep-Export

linux.import.discovery.kindkeepblogger = möglicher Google-Keep- und Blogger-Export

linux.import.discovery.metasized = { $folder } · { $size } · { $date }

linux.import.discovery.metaunsized = { $folder } · { $date }

linux.import.discovery.mixedcaveatgemini = gemischte ZIP-Datei · wenn du diese wählst, wird die gesamte Datei zur Importverarbeitung an dein Journal übertragen; dein Journal entfernt die hochgeladene Kopie danach wieder, außer "Originale behalten" ist für Gemini eingeschaltet.

linux.import.discovery.mixedcaveattakeout = gemischte ZIP-Datei · wenn du diese wählst, wird die gesamte Datei zur Importverarbeitung an dein Journal übertragen; dein Journal entfernt die hochgeladene Kopie danach wieder.
linux.import.discovery.actionimportkeep = Google Keep importieren…
linux.import.discovery.actionimportblogger = Blogger importieren…
linux.import.discovery.actionimportkeepblogger = Google Keep und Blogger importieren…
linux.import.discovery.a11yimportkeep = Google Keep aus { $name } importieren
linux.import.discovery.a11yimportblogger = Blogger aus { $name } importieren
linux.import.discovery.a11yimportkeepblogger = Google Keep und Blogger aus { $name } importieren
linux.import.discovery.reasonphotoskeep = ZIP-Liste passt zu Google Fotos und Google Keep.
linux.import.discovery.reasonphotosblogger = ZIP-Liste passt zu Google Fotos und Blogger.
linux.import.discovery.reasonphotoskeepblogger = ZIP-Liste passt zu Google Fotos, Google Keep und Blogger.
linux.import.discovery.mixedcaveatphotosdualkeep = das Scannen von Fotos läuft direkt am Speicherort, ohne die gesamte Datei zu kopieren, und nur erinnerungswürdige Fotos werden übernommen. wenn du Google Keep importierst, geht die gesamte Datei zur Importverarbeitung an dein Journal, einschließlich Google Fotos, und nur Google Keep wird übernommen.
linux.import.discovery.mixedcaveatphotosdualblogger = das Scannen von Fotos läuft direkt am Speicherort, ohne die gesamte Datei zu kopieren, und nur erinnerungswürdige Fotos werden übernommen. wenn du Blogger importierst, geht die gesamte Datei zur Importverarbeitung an dein Journal, einschließlich Google Fotos, und nur Blogger wird übernommen.
linux.import.discovery.mixedcaveatphotosdualkeepblogger = das Scannen von Fotos läuft direkt am Speicherort, ohne die gesamte Datei zu kopieren, und nur erinnerungswürdige Fotos werden übernommen. wenn du Google Keep und Blogger importierst, geht die gesamte Datei zur Importverarbeitung an dein Journal, einschließlich Google Fotos, und nur Google Keep und Blogger werden übernommen.
linux.import.discovery.mixedcaveatphotosnoteskeep = gemischte ZIP-Datei · wenn du diese wählst, geht die gesamte Datei zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Google Keep, niemals Google Fotos, und dein Journal entfernt die hochgeladene Kopie danach wieder.
linux.import.discovery.mixedcaveatphotosnotesblogger = gemischte ZIP-Datei · wenn du diese wählst, geht die gesamte Datei zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Blogger, niemals Google Fotos, und dein Journal entfernt die hochgeladene Kopie danach wieder.
linux.import.discovery.mixedcaveatphotosnoteskeepblogger = gemischte ZIP-Datei · wenn du diese wählst, geht die gesamte Datei zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Google Keep und Blogger, niemals Google Fotos, und dein Journal entfernt die hochgeladene Kopie danach wieder.
linux.import.discovery.confirmwithphotoskeepsized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Google Keep, niemals Google Fotos. dein Journal prüft die Datei und entfernt die hochgeladene Kopie nach dem Import automatisch.
linux.import.discovery.confirmwithphotoskeepunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Google Keep, niemals Google Fotos. dein Journal prüft die Datei und entfernt die hochgeladene Kopie nach dem Import automatisch.
linux.import.discovery.confirmwithphotosbloggersized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Blogger, niemals Google Fotos. dein Journal prüft die Datei und entfernt die hochgeladene Kopie nach dem Import automatisch.
linux.import.discovery.confirmwithphotosbloggerunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Blogger, niemals Google Fotos. dein Journal prüft die Datei und entfernt die hochgeladene Kopie nach dem Import automatisch.
linux.import.discovery.confirmwithphotoskeepbloggersized = die gesamte Datei ({ $size }) geht zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Google Keep und Blogger, niemals Google Fotos. dein Journal prüft die Datei und entfernt die hochgeladene Kopie nach dem Import automatisch.
linux.import.discovery.confirmwithphotoskeepbloggerunsized = die gesamte Datei geht zur Importverarbeitung an dein Journal, einschließlich Google Fotos. dieser Import übernimmt nur Google Keep und Blogger, niemals Google Fotos. dein Journal prüft die Datei und entfernt die hochgeladene Kopie nach dem Import automatisch.
linux.import.discovery.confirmbtnsendentire = gesamte Datei senden

linux.import.discovery.onetimeaccess = die solstone-App konnte { $folder } nicht öffnen. prüfe die Ordnerberechtigungen oder wähle einen anderen Ordner.

linux.import.discovery.onetimecloudbody = versuch es mit einem anderen Ordner auf diesem Computer oder wähle die Exportdatei selbst aus.

linux.import.discovery.onetimecloudheadline = die solstone-App kann { $folder } nicht prüfen

linux.import.discovery.otherheader = einmalige Prüfung · { $folder }

linux.import.discovery.othersubnote = wiederholte Prüfungen bleiben auf { $repeatfolder }.

linux.import.discovery.overlaponetime = { $folder } wird auch unter Ordner abgeglichen. die Exportprüfung hier ist davon getrennt und lässt den Abgleich unter Ordner unverändert.

linux.import.discovery.overlaprepeat = { $folder } wird auch unter Ordner abgeglichen. die Exportprüfung hier ist davon getrennt; das Ausschalten hier lässt den Abgleich unter Ordner weiterlaufen.

linux.import.discovery.oversizechip = zu groß

linux.import.discovery.oversizedetailsized = { $size } · diese Datei überschreitet das Importlimit von { $limit }. wenn der Dienst kleinere Exporte anbietet, fordere stattdessen einen kleineren an.

linux.import.discovery.oversizedetailunsized = diese Datei überschreitet das Importlimit von { $limit }. wenn der Dienst kleinere Exporte anbietet, fordere stattdessen einen kleineren an.

linux.import.discovery.pausedaccessbody = frühere Vorschläge wurden ausgeblendet. stelle den Zugriff wieder her oder wähle einen anderen Ordner, um weiterzuprüfen.

linux.import.discovery.pausedaccessheadline = Prüfung pausiert · die solstone-App kann nicht auf { $folder } zugreifen

linux.import.discovery.pausedcloudbody = versuch es mit einem anderen Ordner auf diesem Computer oder wähle die Exportdatei aus { $folder } selbst aus.

linux.import.discovery.pausedcloudheadline = Prüfung pausiert · die solstone-App kann { $folder } nicht prüfen

linux.import.discovery.reasonblogger = ZIP-Liste passt zu einem Blogger-Export.

linux.import.discovery.reasonchat = ZIP-Liste enthält conversations.json. dein Journal erkennt, ob es sich um ChatGPT oder Claude handelt.

linux.import.discovery.reasonenex = .enex-Datei.

linux.import.discovery.reasongemini = ZIP-Liste passt zu einem Gemini-Aktivitäten-Export.

linux.import.discovery.reasonhealth = ZIP-Liste passt zu einem Apple-Health-Export.

linux.import.discovery.reasonjournalfolder = Ordner passt zum Aufbau eines Apple-Journal-Exports.

linux.import.discovery.reasonjournalzip = ZIP-Liste passt zu einem Apple-Journal-Export.

linux.import.discovery.reasonkeep = ZIP-Liste passt zu einem Google-Keep-Export.

linux.import.discovery.reasonkeepblogger = ZIP-Liste passt zu Google Keep und Blogger.

linux.import.discovery.reasonmixedblogger = ZIP-Liste passt zu Blogger zusammen mit weiteren Dateien.

linux.import.discovery.reasonmixedgemini = ZIP-Liste passt zu Gemini-Aktivitäten zusammen mit weiteren Dateien.

linux.import.discovery.reasonmixedkeep = ZIP-Liste passt zu Google Keep zusammen mit weiteren Dateien.

linux.import.discovery.reasonmixedkeepblogger = ZIP-Liste passt zu Google Keep und Blogger zusammen mit weiteren Dateien.

linux.import.discovery.repeatactiveidle = { $folder } wird automatisch geprüft

linux.import.discovery.repeatmeta = zuletzt geprüft { $when }

linux.import.discovery.repeatmetapartial = zuletzt geprüft { $when } · einige Elemente übersprungen

linux.import.discovery.repeatoptinempty = falls du einen Export angefordert hast, der noch nicht da ist, kann die solstone-App { $folder } erneut prüfen: bei ihrem Start, nach dem Aufwachen dieses Computers, beim Öffnen von Import und etwa alle 15 Minuten, während die App läuft. wiederholte Prüfungen lesen auch hier Dateilisten in lokalen ZIP-Dateien und zeigen unter Import eine Zahl, sobald ein neuer Export eintrifft.

linux.import.discovery.repeatoptinenable = { $folder } weiter prüfen

linux.import.discovery.repeatoptinheading = { $folder } weiter prüfen?

linux.import.discovery.repeatoptinmatches = die solstone-App kann { $folder } erneut prüfen: bei ihrem Start, nach dem Aufwachen dieses Computers, beim Öffnen von Import und etwa alle 15 Minuten, während die App läuft. wiederholte Prüfungen lesen auch hier Dateilisten in lokalen ZIP-Dateien. die Ergebnisse dieser Prüfung bleiben unverändert; nur später neu eintreffende Exporte zeigen eine Zahl unter Import.

linux.import.discovery.repeatoptinnotnow = jetzt nicht

linux.import.discovery.scopedefault = prüfe { $folder } auf Exporte, die dein Journal importieren kann. die Prüfung liest Dateinamen und Dateilisten in lokalen ZIP-Dateien dort, auch in nicht zugehörigen ZIP-Dateien; Inhalte bleiben geschlossen, und nichts gelangt in dein Journal, bis du ein Element wählst.

linux.import.discovery.scopemanual = wähle einen lokalen Ordner, um ihn auf Exporte zu prüfen, die dein Journal importieren kann. die Prüfung liest Dateinamen und Dateilisten in lokalen ZIP-Dateien dort, auch in nicht zugehörigen ZIP-Dateien; Inhalte bleiben geschlossen, und nichts gelangt in dein Journal, bis du ein Element wählst.

linux.import.discovery.skippedbody = die solstone-App überspringt Cloud-Platzhalter, damit nichts von selbst heruntergeladen wird, ebenso laufende Downloads, Links, versteckte Elemente, verschlüsselte oder unlesbare ZIP-Dateien, Archive über dem Listenlimit und verbleibende Elemente, wenn ein sehr großer Ordner das Prüflimit erreicht.

linux.import.discovery.skippedcounted = { $count ->
    [one] { $count } Element in { $folder } übersprungen, das nicht geprüft werden konnte.
   *[other] { $count } Elemente in { $folder } übersprungen, die nicht geprüft werden konnten.
}

linux.import.discovery.skippedlimit = einige Elemente in { $folder } konnten nicht geprüft werden.

linux.import.discovery.skippedtoggle = warum einige Elemente übersprungen wurden

linux.import.discovery.splitgap = { $count ->
    [one] Teil { $missing } fehlt hier, und die Gesamtzahl der Teile ist nicht bekannt. die solstone-App setzt Teile nicht automatisch zusammen.
   *[other] die Teile { $missing } fehlen hier, und die Gesamtzahl der Teile ist nicht bekannt. die solstone-App setzt Teile nicht automatisch zusammen.
}

linux.import.discovery.splitguidance = für einen sauberen Import fordere einen kleineren Google-Takeout-Export nur mit dem gewünschten Produkt an.

linux.import.discovery.splitheading = { $count ->
    [one] möglicher geteilter Export · { $count } Teil gefunden
   *[other] möglicher geteilter Export · { $count } Teile gefunden
}

linux.import.discovery.splitunknown = { $count ->
    [one] nur Teil { $parts } ist hier, und die Gesamtzahl der Teile ist nicht bekannt. die solstone-App setzt Teile nicht automatisch zusammen.
   *[other] nur die Teile { $parts } sind hier, und die Gesamtzahl der Teile ist nicht bekannt. die solstone-App setzt Teile nicht automatisch zusammen.
}

linux.import.discovery.stopped = Prüfung von { $folder } beendet und gespeicherte sowie verworfene Vorschläge gelöscht. bereits gewählte Importe bleiben unberührt.

linux.import.discovery.switchbody = die Prüfung von { $oldfolder } wird beendet und die gespeicherte Liste verworfener Vorschläge wird gelöscht. bereits gewählte Importe bleiben unberührt.

linux.import.discovery.switchconfirm = Ordner wechseln

linux.import.discovery.switchheading = wiederholte Prüfungen auf { $newfolder } umstellen?

linux.import.discovery.switchkeep = { $oldfolder } behalten

linux.import.discovery.xdghome = auf diesem Computer ist kein eigener Ordner Downloads eingerichtet. die solstone-App prüft nicht deinen gesamten persönlichen Ordner; wähle stattdessen einen bestimmten Ordner.

linux.import.tilediscovery = { $count ->
    [one] { $count } möglicher Export
   *[other] { $count } mögliche Exporte
}

linux.import.tilediscoverya11y = { $count ->
    [one] Import, { $count } möglicher Export
   *[other] Import, { $count } mögliche Exporte
}

linux.window.takeoutphotos.action.addmissingparts = fehlende Teile hinzufügen…
linux.window.takeoutphotos.action.addmoreparts = weitere Teile hinzufügen…
linux.window.takeoutphotos.action.cancel = abbrechen
linux.window.takeoutphotos.action.cancelimport = Import abbrechen
linux.window.takeoutphotos.action.cancelscan = Scan abbrechen
linux.window.takeoutphotos.action.chooseanotherfolder = anderen Ordner wählen…
linux.window.takeoutphotos.action.choosearchives = Archivteile wählen…
linux.window.takeoutphotos.action.chooseexporttoresume = Export zum Fortsetzen wählen…
linux.window.takeoutphotos.action.choosefolder = entpackten Ordner wählen…
linux.window.takeoutphotos.action.close = schließen
linux.window.takeoutphotos.action.dismiss = schließen
linux.window.takeoutphotos.action.done = fertig
linux.window.takeoutphotos.action.locateexport = Export suchen…
linux.window.takeoutphotos.action.openreview = in deinem Journal prüfen
linux.window.takeoutphotos.action.openupdates = Aktualisierungen öffnen
linux.window.takeoutphotos.action.remove = entfernen
linux.window.takeoutphotos.action.removea11y = { $name } aus der Auswahl entfernen
linux.window.takeoutphotos.action.rescantoresume = zum Fortsetzen erneut scannen
linux.window.takeoutphotos.action.scanagain = erneut scannen
linux.window.takeoutphotos.action.scanexport = Export scannen
linux.window.takeoutphotos.action.startfreshscan = neuen Scan starten
linux.window.takeoutphotos.action.stophere = hier stoppen
linux.window.takeoutphotos.action.tryagain = erneut versuchen
linux.window.takeoutphotos.action.viewinjournal = in deinem Journal anzeigen
linux.window.takeoutphotos.availability.featuredisabled = das Scannen von Google Takeout-Fotos ist in dieser Version noch nicht bereit. dein Export bleibt, wo er ist, und wird nicht kopiert.
linux.window.takeoutphotos.availability.markunconfirmed = bestätige die mark deines Journals, bevor du einen Google Takeout-Export scannst. vorher gelangt nichts in dein Journal.
linux.window.takeoutphotos.availability.offline = dein Journal ist gerade nicht erreichbar. die solstone-App braucht dein Journal, damit es auswählt, welche erinnerungswürdigen Fotos übernommen werden. versuch es noch einmal, sobald die Verbindung wieder steht.
linux.window.takeoutphotos.availability.serviceunavailable = das Scannen von Google Takeout-Fotos ist gerade nicht verfügbar. dein Export bleibt, wo er ist, und wird nicht kopiert.
linux.window.takeoutphotos.availability.unpaired = verbinde ein Journal, um Google Takeout-Fotos zu importieren. dein Journal wählt aus, welche erinnerungswürdigen Fotos übernommen werden.
linux.window.takeoutphotos.cancelconfirm.heading = Übernehmen von Fotos stoppen?
linux.window.takeoutphotos.cancelconfirm.keepgoing = weitermachen
linux.window.takeoutphotos.cancelconfirm.matched = { $count ->
    [one] 1 Foto stimmte bereits mit einem Foto in deinem Journal überein und bleibt verknüpft.
   *[other] { $display } Fotos stimmten bereits mit Fotos in deinem Journal überein und bleiben verknüpft.
}
linux.window.takeoutphotos.cancelconfirm.received = { $count ->
    [one] 1 Foto ist bereits in deinem Journal angekommen und bleibt dort; du kannst diesen Import prüfen oder einzelne Fotos in deinem Journal löschen.
   *[other] { $display } Fotos sind bereits in deinem Journal angekommen und bleiben dort; du kannst diesen Import prüfen oder einzelne Fotos in deinem Journal löschen.
}
linux.window.takeoutphotos.cancelconfirm.remaining = { $count ->
    [one] 1 verbleibendes Foto wird nicht übernommen.
   *[other] { $display } verbleibende Fotos werden nicht übernommen.
}
linux.window.takeoutphotos.cancelconfirm.stop = Übernehmen von Fotos stoppen
linux.window.takeoutphotos.cancelconfirm.untouched = dein Export bleibt unverändert.
linux.window.takeoutphotos.cancelled.bodynone = deinem Journal wurde nichts hinzugefügt. dein Export bleibt, wo er ist.
linux.window.takeoutphotos.cancelled.heading = Import abgebrochen
linux.window.takeoutphotos.cancelled.nomore = es werden keine weiteren Fotos übernommen. dein Export bleibt, wo er ist.
linux.window.takeoutphotos.cancelled.received = { $count ->
    [one] 1 Foto, das bereits angekommen ist, bleibt in deinem Journal.
   *[other] { $display } Fotos, die bereits angekommen sind, bleiben in deinem Journal.
}
linux.window.takeoutphotos.cancelled.stoppedheading = Import gestoppt
linux.window.takeoutphotos.completed.availability = { $count ->
    [one] wenn dein Journal es behält, erscheint es an seinem Tag, sobald dein Journal es beschrieben hat.
   *[other] Fotos, die dein Journal behält, erscheinen an ihren Tagen, sobald dein Journal sie beschrieben hat.
}
linux.window.takeoutphotos.completed.localdups = { $count ->
    [one] 1 doppelte Kopie in diesem Export wurde lokal zusammengefasst.
   *[other] { $display } doppelte Kopien in diesem Export wurden lokal zusammengefasst.
}
linux.window.takeoutphotos.completed.maincopyplain = dein Export bleibt als deine Hauptkopie, wo er ist.
linux.window.takeoutphotos.completed.maincopyreceived = dein Export bleibt als deine Hauptkopie, wo er ist. du kannst diesen Import prüfen oder einzelne Fotos in deinem Journal löschen.
linux.window.takeoutphotos.completed.matched.allbody = { $count ->
    [one] das einzige gewählte Foto stimmte mit einem Foto überein, das schon in deinem Journal ist, und wurde verknüpft, ohne eine weitere Kopie hinzuzufügen.
   *[other] alle { $display } gewählten Fotos stimmten mit Fotos überein, die schon in deinem Journal sind, und wurden verknüpft, ohne eine weitere Kopie hinzuzufügen.
}
linux.window.takeoutphotos.completed.matched.heading = Google Takeout-Fotos zugeordnet
linux.window.takeoutphotos.completed.matched.partialbody = { $count ->
    [one] 1 gewähltes Foto stimmte mit einem Foto überein, das schon in deinem Journal ist, und wurde verknüpft, ohne eine weitere Kopie hinzuzufügen.
   *[other] { $display } gewählte Fotos stimmten mit Fotos überein, die schon in deinem Journal sind, und wurden verknüpft, ohne eine weitere Kopie hinzuzufügen.
}
linux.window.takeoutphotos.completed.otherleftout = { $count ->
    [one] 1 weiteres gewähltes Foto wurde zuvor in deinem Journal ausgelassen und blieb draußen.
   *[other] { $display } weitere gewählte Fotos wurden zuvor in deinem Journal ausgelassen und blieben draußen.
}
linux.window.takeoutphotos.completed.othermatched = { $count ->
    [one] 1 weiteres gewähltes Foto stimmte mit einem Foto überein, das schon in deinem Journal ist, und wurde verknüpft, ohne eine weitere Kopie hinzuzufügen.
   *[other] { $display } weitere gewählte Fotos stimmten mit Fotos überein, die schon in deinem Journal sind, und wurden verknüpft, ohne eine weitere Kopie hinzuzufügen.
}
linux.window.takeoutphotos.completed.othersuppressed = { $count ->
    [one] 1 weiteres gewähltes Foto wurde zuvor aus deinem Journal entfernt und blieb draußen.
   *[other] { $display } weitere gewählte Fotos wurden zuvor aus deinem Journal entfernt und blieben draußen.
}
linux.window.takeoutphotos.completed.received.heading = Google Takeout-Fotos empfangen
linux.window.takeoutphotos.completed.received.plain = { $count ->
    [one] 1 Foto ist in deinem Journal angekommen.
   *[other] { $display } Fotos sind in deinem Journal angekommen.
}
linux.window.takeoutphotos.completed.received.single = { $count ->
    [one] 1 Foto ist in deinem Journal angekommen ({ $date }).
   *[other] { $display } Fotos sind in deinem Journal angekommen ({ $date }).
}
linux.window.takeoutphotos.completed.received.span = { $display } Fotos sind in deinem Journal angekommen ({ $earliest } bis { $latest }).
linux.window.takeoutphotos.completed.stayedout.allleftout = { $count ->
    [one] das einzige gewählte Foto wurde zuvor in deinem Journal ausgelassen und nicht wieder hinzugefügt.
   *[other] alle { $display } gewählten Fotos wurden zuvor in deinem Journal ausgelassen und nicht wieder hinzugefügt.
}
linux.window.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
    [one] das einzige gewählte Foto wurde zuvor aus deinem Journal entfernt und nicht wieder hinzugefügt.
   *[other] alle { $display } gewählten Fotos wurden zuvor aus deinem Journal entfernt und nicht wieder hinzugefügt.
}
linux.window.takeoutphotos.completed.stayedout.heading = keine neuen Fotos hinzugefügt
linux.window.takeoutphotos.destination = Ziel
linux.window.takeoutphotos.details.leftoutreceipt = { $count ->
    [one] 1 zuvor in deinem Journal ausgelassen (blieb draußen)
   *[other] { $display } zuvor in deinem Journal ausgelassen (blieben draußen)
}
linux.window.takeoutphotos.details.linked = { $count ->
    [one] 1 Übereinstimmung bereits in deinem Journal (verknüpft)
   *[other] { $display } Übereinstimmungen bereits in deinem Journal (verknüpft)
}
linux.window.takeoutphotos.details.localdups = { $count ->
    [one] 1 doppelte Kopie im Export zusammengefasst
   *[other] { $display } doppelte Kopien im Export zusammengefasst
}
linux.window.takeoutphotos.details.otherleftout = { $count ->
    [one] 1 weiteres Element ausgelassen
   *[other] { $display } weitere Elemente ausgelassen
}
linux.window.takeoutphotos.details.summary = Importdetails
linux.window.takeoutphotos.details.suppressed = { $count ->
    [one] 1 zuvor aus deinem Journal entfernt (blieb draußen)
   *[other] { $display } zuvor aus deinem Journal entfernt (blieben draußen)
}
linux.window.takeoutphotos.details.unreadable = { $count ->
    [one] 1 unlesbares Element übersprungen
   *[other] { $display } unlesbare Elemente übersprungen
}
linux.window.takeoutphotos.details.unsupported = { $count ->
    [one] 1 Foto in einem nicht unterstützten Format übersprungen
   *[other] { $display } Fotos in nicht unterstützten Formaten übersprungen
}
linux.window.takeoutphotos.empty.noeligible.body = die solstone-App hat in diesem Export keine geeigneten JPEG- oder PNG-Fotos zum Prüfen gefunden. dein Export bleibt unverändert.
linux.window.takeoutphotos.empty.noeligible.heading = keine geeigneten Fotos zum Prüfen
linux.window.takeoutphotos.empty.nomemorable.body = { $count ->
    [one] das eine geprüfte Foto war kein erinnerungswürdiges. dein Export bleibt unverändert.
   *[other] unter den { $display } geprüften Fotos waren keine erinnerungswürdigen Fotos. dein Export bleibt unverändert.
}
linux.window.takeoutphotos.empty.nomemorable.heading = keine erinnerungswürdigen Fotos zum Übernehmen
linux.window.takeoutphotos.empty.nophotos.body = die solstone-App hat in diesem Export keine Fotodateien zum Prüfen gefunden. dein Export bleibt unverändert.
linux.window.takeoutphotos.empty.nophotos.heading = keine Fotos zum Prüfen gefunden
linux.window.takeoutphotos.failed.archive.body = ein oder mehrere Archivteile wirken beschädigt oder unvollständig. lade den betroffenen Teil erneut herunter oder fordere einen neuen Export bei Google Takeout an, und versuch es dann noch einmal. nichts wurde kopiert.
linux.window.takeoutphotos.failed.archive.bodypartial = ein oder mehrere Archivteile wirken beschädigt oder unvollständig. lade den betroffenen Teil erneut herunter oder fordere einen neuen Export bei Google Takeout an, und scanne dann erneut, um verbleibende Fotos zu übernehmen. dein Export bleibt, wo er ist.
linux.window.takeoutphotos.failed.archive.heading = dieses Archiv konnte nicht gelesen werden
linux.window.takeoutphotos.failed.encrypted.body = die solstone-App kann kein passwortgeschütztes Archiv scannen. entpacke es zuerst und wähle stattdessen den Ordner. nichts wurde kopiert.
linux.window.takeoutphotos.failed.encrypted.heading = verschlüsseltes Archiv konnte nicht gelesen werden
linux.window.takeoutphotos.failed.folder.body = die solstone-App konnte das Lesen dieses Ordners nicht abschließen. prüfe, ob er lesbare lokale Dateien ohne Verknüpfungen, Aliasse oder reine Cloud-Platzhalter enthält, und versuch es dann noch einmal. nichts wurde kopiert.
linux.window.takeoutphotos.failed.folder.bodypartial = die solstone-App konnte das Lesen dieses Ordners nicht abschließen. prüfe, ob er lesbare lokale Dateien ohne Verknüpfungen, Aliasse oder reine Cloud-Platzhalter enthält, und scanne dann erneut, um verbleibende Fotos zu übernehmen. dein Export bleibt, wo er ist.
linux.window.takeoutphotos.failed.folder.heading = dieser Exportordner konnte nicht gelesen werden
linux.window.takeoutphotos.failed.generic.body = da ist etwas schiefgelaufen, bevor der Import abgeschlossen war. dein Export bleibt, wo er ist, und wird nicht kopiert.
linux.window.takeoutphotos.failed.generic.bodymsg = { $errorMessage } dein Export bleibt, wo er ist, und wird nicht kopiert.
linux.window.takeoutphotos.failed.generic.bodypartial = da ist etwas schiefgelaufen, bevor der Import abgeschlossen war. dein Export bleibt, wo er ist.
linux.window.takeoutphotos.failed.generic.bodypartialmsg = { $errorMessage } dein Export bleibt, wo er ist.
linux.window.takeoutphotos.failed.generic.heading = Import von Google Takeout-Fotos konnte nicht abgeschlossen werden
linux.window.takeoutphotos.failed.limit.body = dieser Export enthält mehr Dateien oder Daten, als ein einzelner Import direkt am Speicherort fassen kann. fordere bei Google Takeout einen enger eingegrenzten vollständigen Export an, statt nummerierte Teile auszulassen. nichts wurde kopiert.
linux.window.takeoutphotos.failed.limit.bodypartial = dieser Export hat das Limit für einen einzelnen Import direkt am Speicherort überschritten. fordere bei Google Takeout einen enger eingegrenzten vollständigen Export an, statt nummerierte Teile auszulassen. dein Export bleibt, wo er ist.
linux.window.takeoutphotos.failed.limit.heading = Export ist zu groß, um ihn auf einmal zu importieren
linux.window.takeoutphotos.failed.limittgz.body = dieser TGZ-Export hat das Limit für einen TGZ-Import überschritten. entpacke ihn zuerst und wähle den Ordner, oder fordere bei Google Takeout einen ZIP-Export oder einen enger eingegrenzten vollständigen Export an. nichts wurde kopiert.
linux.window.takeoutphotos.failed.limittgz.bodypartial = dieser TGZ-Export hat das Limit für einen TGZ-Import überschritten. entpacke ihn zuerst und wähle den Ordner, oder fordere bei Google Takeout einen ZIP-Export oder einen enger eingegrenzten vollständigen Export an, um verbleibende Fotos zu übernehmen. dein Export bleibt, wo er ist.
linux.window.takeoutphotos.failed.limittgz.heading = Export ist zu groß für einen TGZ-Import
linux.window.takeoutphotos.failed.space.body = gib am Speicherort deines Journals Speicherplatz frei und starte dann erneut. dein Export bleibt, wo er ist.
linux.window.takeoutphotos.failed.space.bodypartial = gib am Speicherort deines Journals Speicherplatz frei und scanne dann deinen unveränderten Export erneut, um den Rest zu übernehmen. dein Export bleibt, wo er ist.
linux.window.takeoutphotos.failed.space.heading = nicht genug Speicherplatz für dein Journal
linux.window.takeoutphotos.heading = Google Takeout-Fotos
linux.window.takeoutphotos.how.b1 = die solstone-App liest aus deinen ZIP- oder TGZ-Teilen oder einem entpackten Exportordner lokal Datums- und Ortsangaben von Fotos, Favoriten sowie, ob ein Element ein Bildschirmfoto, geteilt oder im Papierkorb ist.
linux.window.takeoutphotos.how.b2 = dein Journal wählt allein anhand dieser Angaben aus, welche erinnerungswürdigen Fotos zu deinen Tagen gehören; Dateipfade, Dateinamen, Albumnamen und Personenlisten bleiben auf diesem Computer.
linux.window.takeoutphotos.how.b3 = es gelangen keine Bilddateien in dein Journal, bevor du bestätigst, und danach werden nur kleine Kopien der gewählten Fotos übernommen.
linux.window.takeoutphotos.how.b4 = geteilte Fotos bleiben draußen, außer du hast sie als Favoriten markiert.
linux.window.takeoutphotos.how.b5 = diese Version liest JPEG- und PNG-Fotos; Videos werden übersprungen, und andere Fotoformate wie HEIC werden übersprungen und gezählt.
linux.window.takeoutphotos.how.b6 = TGZ-Archive brauchen nach deiner Bestätigung einen zweiten lokalen Lesedurchlauf für die gewählten Fotos.
linux.window.takeoutphotos.how.b7 = reine Cloud-Platzhalter werden nicht heruntergeladen; eine Anmeldung bei Google findet nie statt, und dein Export wird nie von selbst weiter geprüft.
linux.window.takeoutphotos.how.trigger = so funktioniert das Scannen
linux.window.takeoutphotos.interrupted.changedheading = pausiert · Export geändert
linux.window.takeoutphotos.interrupted.changedscanbody = da sich der Export während des Scans geändert hat, starte einen neuen Scan. es ist nichts in dein Journal gelangt.
linux.window.takeoutphotos.interrupted.changedtransferbody = da sich der Export seit dem Scannen geändert hat, starte einen neuen Scan, um verbleibende Fotos zu übernehmen.
linux.window.takeoutphotos.interrupted.errorbodyinplace = etwas hat diesen Import unterbrochen, bevor er abgeschlossen war. scanne deinen unveränderten Export erneut und bestätige noch einmal, um verbleibende Fotos zu übernehmen.
linux.window.takeoutphotos.interrupted.errorbodyinplacemsg = { $errorMessage } scanne deinen unveränderten Export erneut und bestätige noch einmal, um verbleibende Fotos zu übernehmen.
linux.window.takeoutphotos.interrupted.errorbodyrechoose = etwas hat diesen Import unterbrochen, bevor er abgeschlossen war. wähle deinen unveränderten Export noch einmal, um ihn erneut zu scannen und das Übernehmen verbleibender Fotos zu bestätigen.
linux.window.takeoutphotos.interrupted.errorbodyrechoosemsg = { $errorMessage } wähle deinen unveränderten Export noch einmal, um ihn erneut zu scannen und das Übernehmen verbleibender Fotos zu bestätigen.
linux.window.takeoutphotos.interrupted.missingbody = verbinde das Laufwerk erneut oder suche den unveränderten Export, um erneut zu scannen und den Rest zu übernehmen.
linux.window.takeoutphotos.interrupted.missingheading = Fortsetzen nicht möglich · Export nicht gefunden
linux.window.takeoutphotos.interrupted.offlineautobody = wird automatisch fortgesetzt, wenn sich dein Journal wieder verbindet, bevor dieser Durchlauf abläuft; sonst kannst du deinen unveränderten Export zum Abschließen erneut scannen.
linux.window.takeoutphotos.interrupted.offlineautoheading = pausiert · wartet auf dein Journal
linux.window.takeoutphotos.interrupted.offlinemanualheading = pausiert · Journal nicht erreichbar
linux.window.takeoutphotos.interrupted.offlinemanualinplacebody = dein Journal war nicht erreichbar. sobald es sich wieder verbindet, scanne deinen unveränderten Export erneut und bestätige noch einmal, um verbleibende Fotos zu übernehmen.
linux.window.takeoutphotos.interrupted.offlinemanualrechoosebody = dein Journal war nicht erreichbar. sobald es sich wieder verbindet, wähle deinen unveränderten Export noch einmal, um ihn erneut zu scannen und das Übernehmen verbleibender Fotos zu bestätigen.
linux.window.takeoutphotos.interrupted.restartbodyinplace = { $count ->
    [one] 1 Foto ist noch zu übernehmen. scanne deinen unveränderten Export erneut und bestätige noch einmal, um es zu übernehmen.
   *[other] { $display } Fotos sind noch zu übernehmen. scanne deinen unveränderten Export erneut und bestätige noch einmal, um den Rest zu übernehmen.
}
linux.window.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
    [one] 1 Foto ist noch zu übernehmen. wähle deinen unveränderten Export noch einmal, um ihn erneut zu scannen und das Übernehmen zu bestätigen.
   *[other] { $display } Fotos sind noch zu übernehmen. wähle deinen unveränderten Export noch einmal, um ihn erneut zu scannen und das Übernehmen des Rests zu bestätigen.
}
linux.window.takeoutphotos.interrupted.restartbodyunknown = dein vorheriger Import wurde nicht abgeschlossen. wähle deinen unveränderten Export noch einmal, um ihn erneut zu scannen und das Übernehmen verbleibender Fotos zu bestätigen.
linux.window.takeoutphotos.interrupted.restartheadingcounts = { $count ->
    [one] Import pausiert bei { $doneDisplay } von 1 gewähltem Foto
   *[other] Import pausiert bei { $doneDisplay } von { $totalDisplay } gewählten Fotos
}
linux.window.takeoutphotos.interrupted.restartheadingplain = Import pausiert
linux.window.takeoutphotos.interrupted.scanbody = es ist nichts in dein Journal gelangt. dein Export bleibt, wo er ist.
linux.window.takeoutphotos.interrupted.scanheading = Scan wurde nicht abgeschlossen
linux.window.takeoutphotos.issue.cloud.body = die solstone-App öffnet keine reinen Cloud-Platzhalter, um keine Downloads auszulösen. lade zuerst den vollständigen Export lokal herunter und wähle ihn dann erneut.
linux.window.takeoutphotos.issue.cloud.heading = { $count ->
    [one] 1 Datei ist nicht auf diesen Computer heruntergeladen
   *[other] { $display } Dateien sind nicht auf diesen Computer heruntergeladen
}
linux.window.takeoutphotos.issue.gap.bodyplural = Google Takeout kann ein Foto in einen Teil und die zugehörige Datumsdatei in einen anderen legen. füge vor dem Scannen die Teile { $missing } hinzu, damit Fotos über Teile hinweg ihren Datumsdateien zugeordnet werden.
linux.window.takeoutphotos.issue.gap.bodysingular = Google Takeout kann ein Foto in einen Teil und die zugehörige Datumsdatei in einen anderen legen. füge vor dem Scannen Teil { $missing } hinzu, damit Fotos über Teile hinweg ihren Datumsdateien zugeordnet werden.
linux.window.takeoutphotos.issue.gap.headingplural = Teile { $missing } fehlen
linux.window.takeoutphotos.issue.gap.headingsingular = Teil { $missing } fehlt
linux.window.takeoutphotos.issue.location.body = wähle Dateien oder einen Ordner auf einem lokalen Laufwerk, keine Verknüpfung, keinen Alias und keinen Netzwerkordner. nichts wurde kopiert.
linux.window.takeoutphotos.issue.location.heading = nicht unterstützter Exportspeicherort
linux.window.takeoutphotos.issue.mixed.body = wähle verschiedene, nummerierte ZIP- oder TGZ-Teile aus einem einzigen Google Takeout-Export.
linux.window.takeoutphotos.issue.mixed.heading = diese Teile können nicht zusammen gescannt werden
linux.window.takeoutphotos.issue.notphotos.body = die solstone-App hat in deiner Auswahl keinen Google Fotos-Export gefunden. deine Dateien bleiben unverändert.
linux.window.takeoutphotos.issue.notphotos.bodysuggested = das sieht eher nach { $kind } als nach Google Fotos aus. wähle es stattdessen über "Dateien wählen…".
linux.window.takeoutphotos.issue.notphotos.heading = hier keine Google Fotos gefunden
linux.window.takeoutphotos.issue.pickerlimit.body = du kannst bis zu 128 Archivteile auf einmal wählen, daher wurde diese Auswahl geleert, einschließlich aller zuvor gewählten Teile. wähle alle Teile erneut in Gruppen von bis zu 128 und nutze "weitere Teile hinzufügen…", bevor du einen einzelnen Scan startest. diese Grenze bedeutet nicht, dass du einen neuen Export brauchst, und frühere Importe sowie jeder pausierte Import bleiben unberührt.
linux.window.takeoutphotos.issue.pickerlimit.heading = zu viele Archivteile auf einmal gewählt
linux.window.takeoutphotos.issue.unreadable.body = die solstone-App konnte diesen lokalen Export nicht öffnen. prüfe, ob die Dateien auf einem lokalen Laufwerk lesbar sind, und versuch es noch einmal. nichts wurde kopiert.
linux.window.takeoutphotos.issue.unreadable.heading = deine Auswahl konnte nicht gelesen werden
linux.window.takeoutphotos.picker.helper = wähle alle ZIP- oder TGZ-Teile eines Exports aus oder wähle einen entpackten Google Takeout-Ordner.
linux.window.takeoutphotos.preparing.archives = { $count ->
    [one] 1 Archivteil ausgewählt ({ $size })
   *[other] { $display } Archivteile ausgewählt ({ $size })
}
linux.window.takeoutphotos.preparing.folder = entpackter Exportordner: { $folder }
linux.window.takeoutphotos.preparing.tgznote = TGZ-Teile werden der Reihe nach vollständig gelesen, daher lesen das Scannen und das Übernehmen der gewählten Fotos das Archiv jeweils einmal lokal.
linux.window.takeoutphotos.preparing.unknowntotal = { $count ->
    [one] Teil { $parts } ist ausgewählt. Google Takeout gibt nicht an, wie viele Teile ein Export hat, also füge vor dem Scannen alle übrigen Teile hinzu.
   *[other] Teile { $parts } sind ausgewählt. Google Takeout gibt nicht an, wie viele Teile ein Export hat, also füge vor dem Scannen alle übrigen Teile hinzu.
}
linux.window.takeoutphotos.prescan.disclosure = dein Export bleibt genau dort, wo er ist, und bleibt deine Hauptkopie. die solstone-App kopiert nie das gesamte Archiv, und nur erinnerungswürdige Fotos werden als kleine Kopien übernommen. bei einem großen Export kann das lokale Lesen eine Weile dauern.
linux.window.takeoutphotos.recap.leftout = { $count ->
    [one] 1 gewähltes Foto wurde zuvor in deinem Journal ausgelassen und blieb draußen.
   *[other] { $display } gewählte Fotos wurden zuvor in deinem Journal ausgelassen und blieben draußen.
}
linux.window.takeoutphotos.recap.matched = { $count ->
    [one] 1 gewähltes Foto stimmte mit einem Foto überein, das schon in deinem Journal ist, und bleibt verknüpft.
   *[other] { $display } gewählte Fotos stimmten mit Fotos überein, die schon in deinem Journal sind, und bleiben verknüpft.
}
linux.window.takeoutphotos.recap.none = es sind noch keine neuen Fotos angekommen.
linux.window.takeoutphotos.recap.received = { $count ->
    [one] 1 Foto ist bereits in deinem Journal angekommen und bleibt dort.
   *[other] { $display } Fotos sind bereits in deinem Journal angekommen und bleiben dort.
}
linux.window.takeoutphotos.recap.suppressed = { $count ->
    [one] 1 gewähltes Foto wurde zuvor aus deinem Journal entfernt und blieb draußen.
   *[other] { $display } gewählte Fotos wurden zuvor aus deinem Journal entfernt und blieben draußen.
}
linux.window.takeoutphotos.review.body = dein Scan ist abgeschlossen. prüfe die gewählten Fotos, den Zeitraum und die Details in deinem Journal, bevor etwas hereinkommt. dein Export bleibt, wo er ist.
linux.window.takeoutphotos.review.bodyresuming = der erneute Scan deines unveränderten Exports ist abgeschlossen. bestätige in deinem Journal, um verbleibende Fotos zu übernehmen. dein Export bleibt, wo er ist.
linux.window.takeoutphotos.review.heading = bereit zum Prüfen in deinem Journal
linux.window.takeoutphotos.review.headingresuming = bereit zum Bestätigen in deinem Journal
linux.window.takeoutphotos.scan.localdetail = Fotodetails und Datumsangaben werden lokal gelesen und zugeordnet. noch keine Fotos übernommen.
linux.window.takeoutphotos.scan.localheading = dein Export wird direkt am Speicherort gescannt…
linux.window.takeoutphotos.scan.partcounter = Teil { $done } von { $total }
linux.window.takeoutphotos.scan.photoschecked = { $count ->
    [one] 1 Foto geprüft
   *[other] { $display } Fotos geprüft
}
linux.window.takeoutphotos.scan.photosfound = { $count ->
    [one] 1 Foto gefunden
   *[other] { $display } Fotos gefunden
}
linux.window.takeoutphotos.scan.selectingdetail = dein Journal wählt anhand dieser Angaben aus, welche Fotos zu deinen Tagen gehören. noch keine Fotos übernommen.
linux.window.takeoutphotos.scan.selectingheading = erinnerungswürdige Fotos werden mit deinem Journal ausgewählt…
linux.window.takeoutphotos.scan.unreadableskipped = { $count ->
    [one] 1 unlesbares Element übersprungen
   *[other] { $display } unlesbare Elemente übersprungen
}
linux.window.takeoutphotos.scan.unsupportedskipped = { $count ->
    [one] 1 Foto in einem nicht unterstützten Format übersprungen
   *[other] { $display } Fotos in nicht unterstützten Formaten übersprungen
}
linux.window.takeoutphotos.tile.attention = Google Takeout-Fotos · öffne den Import, um zu sehen, warum
linux.window.takeoutphotos.tile.paused = Google Takeout-Fotos
linux.window.takeoutphotos.tile.review = Google Takeout-Fotos prüfen
linux.window.takeoutphotos.tile.scanning = Google Takeout-Fotos
linux.window.takeoutphotos.tile.scanningword = wird gescannt
linux.window.takeoutphotos.tile.sending = { $count ->
    [one] { $doneDisplay } von 1 Google Takeout-Foto
   *[other] { $doneDisplay } von { $totalDisplay } Google Takeout-Fotos
}
linux.window.takeoutphotos.transfer.arrived = { $count ->
    [one] 1 Foto ist in deinem Journal angekommen.
   *[other] { $display } Fotos sind in deinem Journal angekommen.
}
linux.window.takeoutphotos.transfer.availability = Fotos, die dein Journal behält, erscheinen an ihren Tagen, sobald dein Journal sie beschrieben hat.
linux.window.takeoutphotos.transfer.heading = gewählte Fotos werden übernommen…
linux.window.takeoutphotos.transfer.linked = { $count ->
    [one] 1 Foto stimmte mit einem Foto überein, das schon in deinem Journal ist, und wurde verknüpft, ohne eine weitere Kopie hinzuzufügen.
   *[other] { $display } Fotos stimmten mit Fotos überein, die schon in deinem Journal sind, und wurden verknüpft, ohne eine weitere Kopie hinzuzufügen.
}
linux.window.takeoutphotos.transfer.progressarrived = { $count ->
    [one] { $doneDisplay } von 1 Foto in deinem Journal angekommen
   *[other] { $doneDisplay } von { $totalDisplay } Fotos in deinem Journal angekommen
}
linux.window.takeoutphotos.transfer.progressfinished = { $count ->
    [one] { $doneDisplay } von 1 gewähltem Foto abgeschlossen
   *[other] { $doneDisplay } von { $totalDisplay } gewählten Fotos abgeschlossen
}
linux.window.takeoutphotos.transfer.tgznote = gewählte Fotos werden lokal aus deinem TGZ-Archiv gelesen.
linux.window.takeoutphotos.transfer.unreadableskipped = { $count ->
    [one] 1 unlesbares Element wurde während des Scans übersprungen.
   *[other] { $display } unlesbare Elemente wurden während des Scans übersprungen.
}
linux.window.takeoutphotos.transfer.unsupportedskipped = { $count ->
    [one] 1 Foto in einem nicht unterstützten Format wurde während des Scans übersprungen.
   *[other] { $display } Fotos in nicht unterstützten Formaten wurden während des Scans übersprungen.
}
linux.window.takeoutphotos.unsupported.body = dein Journal braucht eine Aktualisierung, um Fotos aus einem Google Takeout-Scan direkt am Speicherort auszuwählen. dein Export bleibt, wo er ist, und wird nicht kopiert.
linux.window.takeoutphotos.unsupported.heading = aktualisiere dein Journal, um Google Takeout-Fotos zu importieren
linux.window.takeoutphotos.discovery.kindphotos = möglicher Google Fotos-Export
linux.window.takeoutphotos.discovery.kindphotosmixedzip = möglicher Google Fotos-Export · gemischte ZIP-Datei
linux.window.takeoutphotos.discovery.kindphotosmixedexport = möglicher Google Fotos-Export · gemischter Export
linux.window.takeoutphotos.discovery.reasonphotos = ZIP-Liste passt zu Google Fotos.
linux.window.takeoutphotos.discovery.reasonphotosgroup = { $count ->
    [one] ZIP-Liste passt in 1 Teil zu Google Fotos.
   *[other] ZIP-Listen passen in { $display } Teilen zu Google Fotos.
}
linux.window.takeoutphotos.discovery.guarantee = gescannt wird direkt am Speicherort. es wird nicht das gesamte Archiv kopiert, nur erinnerungswürdige Fotos werden importiert, und dein Export bleibt die Hauptkopie.
linux.window.takeoutphotos.discovery.mixedcaveat = andere Google Takeout-Produkte in diesem Export werden hier nicht importiert. fordere einen separaten Export ohne Google Fotos an, um ein anderes unterstütztes Google Takeout-Produkt zu importieren.
linux.window.takeoutphotos.discovery.action.scanphotos = Fotos scannen…
linux.window.takeoutphotos.discovery.a11y.scanphotos = Fotos aus { $name } prüfen und scannen
linux.import.recent.arrived.plain.a11y = { $name }, hat dein Journal erreicht, { $when }.
linux.import.recent.complete = Import abgeschlossen
linux.import.recent.complete.rel = Import abgeschlossen · { $when }
linux.import.recent.complete.a11y = { $name }, Import abgeschlossen, { $when }. in deinem Journal öffnen.
linux.import.recent.complete.plain.a11y = { $name }, Import abgeschlossen, { $when }.
linux.import.recent.failed = Import fehlgeschlagen
linux.import.recent.failed.rel = Import fehlgeschlagen · { $when }
linux.import.recent.failed.a11y = { $name }, Import fehlgeschlagen, { $when }. in deinem Journal öffnen.
linux.import.recent.failed.plain.a11y = { $name }, Import fehlgeschlagen, { $when }.

linux.pair.insecurerelay = dieser Link verwendet eine Relay-Adresse ohne HTTPS. rufe in deinem Journal einen neuen Kopplungslink ab.

linux.pair.abandon = Kopplung von vorn beginnen?

linux.pair.abandonbody = wenn du von vorn beginnst, wird diese nicht abgeschlossene Kopplung hier entfernt. du brauchst einen neuen Link aus deinem Journal.

linux.pair.alreadypaired = dieser Computer ist schon gekoppelt. deine aktuelle Kopplung hat sich nicht geändert.

linux.pair.checking = Verbindung wird geprüft…

linux.pair.cleared = die nicht abgeschlossene Kopplung auf diesem Computer wurde entfernt. hol dir einen neuen Kopplungslink aus deinem Journal.

linux.pair.compare = vergleiche beide Bilder, ihre Farben und Winkel sowie beide Wörter mit der mark in der Ansicht Netzwerk deines Journals.

linux.pair.connected = verbunden mit deinem Journal

linux.pair.details = vollständige mark

linux.pair.disconnect = diesen Computer trennen

linux.pair.disconnectbody = was schon in deinem Journal angekommen ist, bleibt dort. von diesem Computer geht nichts mehr in dein Journal, und was noch wartet, geht an das nächste Journal, das du koppelst. dein Journal kann diesen Computer noch aufführen, bis du ihn dort entfernst.

linux.pair.disconnectfailed = das Trennen dieses Computers konnte nicht abgeschlossen werden. starte die solstone-App neu und prüfe deine Kopplung.

linux.pair.disconnectfirst = dieser Computer ist schon gekoppelt. trenne diesen Computer zuerst, um ein neues Journal zu koppeln. deine aktuelle Kopplung hat sich nicht geändert.

linux.pair.disconnecttitle = diesen Computer trennen?

linux.pair.ended = diese Kopplung ist beendet

linux.pair.endedbody = dieses Gerät braucht eine neue Kopplung, um sich mit deinem Journal zu verbinden.

linux.pair.incompatible = dieser Computer hat schon eine gespeicherte Kopplung, die hier nicht ersetzt werden kann. deine aktuelle Kopplung hat sich nicht geändert.

linux.pair.incomplete = die mark braucht beide Farben, Bilder und Winkel, dann beide Wörter.

linux.pair.intact = deine aktuelle Kopplung hat sich nicht geändert.

linux.pair.interrupted = die Kopplung wurde gestoppt, bevor du die mark prüfen konntest. öffne einen neuen Link aus deinem Journal.

linux.pair.invalid = dieser Kopplungslink funktioniert nicht. hol dir einen neuen aus deinem Journal.

linux.pair.keep = diesen Versuch behalten

linux.pair.keeppaired = gekoppelt lassen

linux.pair.link = neuen Link verwenden

linux.pair.local = mit dem Journal auf diesem Computer koppeln?

linux.pair.localcheck = prüfe die mark in der Ansicht Netzwerk deines Journals, bevor du koppelst.

linux.pair.localfail = das Journal auf diesem Computer konnte nicht überprüft werden. öffne dein Journal unter demselben Benutzerkonto und versuch es noch einmal.

linux.pair.localmismatch = das Journal auf diesem Computer stimmt nicht mit dem Kopplungslink überein. beginne in deinem Journal erneut.

linux.pair.mismatch = die marks stimmen nicht überein. hol dir einen neuen Kopplungslink aus deinem Journal.

linux.pair.nothingtoclear = es gibt keine nicht abgeschlossene Kopplung zum Entfernen.

linux.pair.pending = dein Fortschritt ist auf diesem Gerät. versuch es noch einmal, um die Kopplung abzuschließen.

linux.pair.restart = Kopplung von vorn beginnen

linux.pair.retained = deine Kopplung ist noch auf diesem Gerät. prüfe, ob dein Journal läuft, und versuch es noch einmal.

linux.pair.stopapp = beende die solstone-App, bevor du diesen Befehl ausführst, und starte sie danach wieder.

linux.pair.storage = die Kopplungsdetails auf diesem Computer konnten nicht gelesen oder gespeichert werden.

linux.pair.terminal = gib die vollständige mark aus der Ansicht Netzwerk deines Journals ein. du kannst auch nur die Wörter und Zahlen der Reihe nach eingeben, mit Leerzeichen dazwischen.

linux.pair.unfinished = die Kopplung ist nicht bestätigt

linux.pair.unknown = die Verbindung konnte nicht überprüft werden

linux.pair.unreadable = die mark deines Journals konnte nicht angezeigt werden. versuch es noch einmal, bevor du koppelst.
linux.addmore.localclaudecodedesc = was du in Claude Code getippt hast, die Antwort davor und die letzte Antwort jeder Sitzung
linux.addmore.localcodexdesc = was du in Codex getippt hast, die Antwort davor und die letzte Antwort jeder Sitzung
linux.agents.automationwarning = nutze das nur für Sitzungen, in die du selbst tippst. vermeide es, wenn ein anderes Tool { $agent } hier steuert oder einbettet, da automatisierte Eingaben genauso aussehen wie deine.
linux.agents.checking = Sitzungen werden geprüft…
linux.agents.checkingdetail = deine { $agent }-Sitzungen werden geprüft…
linux.agents.choicehelper = mit "eingeschaltet lassen" geht dein vorhandener Verlauf in dein Journal, und die Quelle bleibt für neue Sitzungen an. mit "einmal importieren" holst du deinen vorhandenen Verlauf einmal herein, und sie bleibt aus.
linux.agents.claudecodebreath = die solstone-App nimmt entgegen, was du in Claude Code getippt hast, zusammen mit der Antwort davor sowie der letzten Antwort jeder Sitzung, sobald die Sitzung 30 Minuten lang ruhig war. all das geht in dein Journal. Tool-Ausgaben sowie nicht interaktive oder SDK-Sitzungen bleiben draußen. Prompts, die älter sind als die aufbewahrten Transkripte von Claude Code, kommen ohne Antworten an.
linux.agents.cli.about = Sitzungsquellen für Claude Code und Codex verwalten
linux.agents.cli.busyline = { $agent }-Sitzungen werden bearbeitet…
linux.agents.cli.helpwarning = nutze das nur für Sitzungen, in die du selbst tippst. vermeide es, wenn ein anderes Tool Claude Code oder Codex hier steuert oder einbettet, da automatisierte Eingaben genauso aussehen wie deine.
linux.agents.cli.nonefound = keine Sitzungsprotokolle von Claude Code oder Codex an den üblichen Orten gefunden.
linux.agents.cli.notdetected = keine { $agent }-Sitzungsprotokolle am üblichen Ort gefunden.
linux.agents.cli.offabout = eine Coding-Agent-Quelle ausschalten
linux.agents.cli.onabout = eine Coding-Agent-Quelle einschalten (inklusive vorhandenem Verlauf)
linux.agents.cli.onceabout = vorhandenen Verlauf einmal importieren, ohne die Quelle einzuschalten
linux.agents.cli.oncestarted = dein { $agent }-Verlauf wird einmal importiert. danach bleibt { $agent } aus.
linux.agents.cli.statusabout = erkannte Coding-Agent-Quellen und ihren Status anzeigen
linux.agents.cli.statusline = { $agent }: { $state }
linux.agents.cli.turnedoff = { $agent } ist aus. was bereits in deinem Journal ist, bleibt dort.
linux.agents.cli.turnedon = { $agent } ist an, inklusive deines vorhandenen Verlaufs.
linux.agents.cli.warning = Hinweis: nutze das nur für Sitzungen, in die du selbst tippst. vermeide es, wenn ein anderes Tool { $agent } hier steuert oder einbettet, da automatisierte Eingaben genauso aussehen wie deine.
linux.agents.codexbreath = die solstone-App nimmt entgegen, was du in Codex getippt hast, zusammen mit der Antwort davor sowie der letzten Antwort jeder Sitzung, sobald die Sitzung 30 Minuten lang ruhig war. all das geht in dein Journal. Tool-Ausgaben sowie nicht interaktive oder SDK-Sitzungen bleiben draußen.
linux.agents.importing = Verlauf wird importiert…
linux.agents.importingdetail = dein { $agent }-Verlauf wird importiert…
linux.agents.importonce = einmal importieren
linux.agents.keepon = eingeschaltet lassen
linux.agents.paused = pausiert, solange die solstone-App pausiert ist.
linux.agents.staysinjournal = was bereits in deinem Journal ist, bleibt dort, wenn du das ausschaltest.
linux.agents.trouble = Probleme mit deinen { $agent }-Sitzungen. prüfe, ob deine { $agent }-Sitzungsprotokolle lesbar sind und dein Journal erreichbar sowie auf dem neuesten Stand ist, und versuch es dann noch einmal.
linux.agents.troublesub = konnte nicht abgeschlossen werden
linux.agents.turnoff = ausschalten
linux.agents.waiting = { $count ->
    [one] 1 wartet auf den Abgleich
   *[other] { $display } warten auf den Abgleich
}
linux.copy.noticealerts = Benachrichtigungen auf diesem Computer
linux.copy.noticealertsoff = aus. schalte das ein, um Desktop-Banner über deine Desktop-Sitzung zu erhalten.
linux.copy.noticealertson = an. neue Benachrichtigungen erscheinen als Desktop-Banner.
linux.copy.noticeapionly = der Benachrichtigungsverlauf ist in deinem Journal noch nicht bereit. aktualisiere dein Journal, um ihn hier zu öffnen.
linux.copy.noticedenied = dieser Computer kann den Benachrichtigungsverlauf nicht öffnen.
linux.copy.noticeheadless = Befehlszeilen-Installationen ohne Desktop zeigen keine Banner. öffne stattdessen den Benachrichtigungsverlauf in deinem Journal.
linux.copy.noticehistory = Benachrichtigungsverlauf
linux.copy.noticehistorybody = in deinem Journal gespeicherte Benachrichtigungen öffnen.
linux.copy.noticehistoryopen = Benachrichtigungsverlauf öffnen
linux.copy.noticelocked = entsperre dein Journal und versuch es mit dem Benachrichtigungsverlauf erneut.
linux.copy.noticeportal = einige Linux-Desktops öffnen die App nicht, wenn du auf ein Banner klickst. passiert beim Klicken nichts, öffne den Benachrichtigungsverlauf hier.
linux.copy.noticesection = Benachrichtigungen
linux.copy.noticeunavailable = in dieser Sitzung hat kein Desktop-Benachrichtigungsdienst geantwortet. der Benachrichtigungsverlauf funktioniert hier weiterhin.
linux.copy.noticeunsupported = dein Journal hat noch keinen Benachrichtigungsverlauf.
linux.glow.close.a11y = Glow schließen
linux.glow.editor.placeholder.a11y = getippter Gedanke
linux.glow.guide.desktop.body = im Sprachmodus ist dein Mikrofon an, und was du teilst, geht direkt in dein Journal. Glows bringen deinem Journal außerdem deine eigene Stimme bei.
linux.glow.guide.desktop.cta = verstanden
linux.glow.guide.desktop.title = so funktioniert Glow
linux.glow.guide.footer.desktop = Tippen schaltet das Mikrofon stumm. der Glow endet auch, wenn du das Fenster wechselst oder minimierst oder den Bildschirm sperrst.
linux.glow.guide.motion.pause.a11y = Animationen pausieren
linux.glow.guide.motion.play.a11y = Animationen abspielen
linux.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W oder oben rechts auf × zeigen
linux.glow.guide.tile.finish.title = beenden
linux.glow.guide.tile.open.caption.linux = Ctrl+G in der App · Panel-Symbol oder Glow-Einstellungen
linux.glow.guide.tile.open.title = Glow öffnen
linux.glow.guide.tile.type.caption.desktop = in die Mitte klicken oder lostippen
linux.glow.guide.tile.type.title = stattdessen tippen
linux.glow.guide.tile.voice.caption.winlinux = auf den Rand klicken oder Ctrl+Shift+M
linux.glow.guide.tile.voice.title = zurück zum Sprechen
linux.glow.home.action.hint.desktop = öffnet einen privaten Bereich zum Sprechen oder Tippen in dein Journal
linux.glow.menu.item = Glow öffnen
linux.glow.mode.type.a11y = zum Tippen wechseln
linux.glow.mode.voice.a11y = zum Sprechen wechseln
linux.glow.name = Glow
linux.glow.settings.guide.button = zeigen, wie Glow funktioniert
linux.glow.settings.inputs.heading = Eingänge
linux.glow.settings.mic.default = Systemstandard
linux.glow.settings.mic.label = Mikrofon
linux.glow.settings.mic.listfailed = Mikrofone konnten nicht aufgelistet werden
linux.glow.settings.mic.none = kein Mikrofon gefunden
linux.glow.settings.mic.selectedmissing = { $name } ist nicht verbunden
linux.glow.settings.savefailed = deine Glow-Einstellungen konnten nicht gespeichert werden. versuch es in einem Moment noch einmal.
linux.glow.settings.scene.garden = Garten
linux.glow.settings.scene.heading = Szene
linux.glow.settings.scene.stars = Sterne
linux.glow.settings.sensitivity.heading = Stimmempfindlichkeit
linux.glow.settings.sensitivity.help = wie stark die Szene auf eine leise Stimme reagiert.
linux.glow.settings.sensitivity.reset = auf 3x zurücksetzen
linux.glow.state.miclost = Mikrofon getrennt · zum Tippen gewechselt
linux.glow.state.micmissing = kein Mikrofon gefunden · nur Tippen
linux.glow.state.micselectedmissing = gewähltes Mikrofon nicht verbunden · nur Tippen
linux.glow.state.micunavailable = Mikrofon nicht verfügbar · nur Tippen
linux.glow.state.notready = Glow ist auf diesem Gerät noch nicht bereit. er muss noch die Einrichtung aus deinem Journal abschließen.
linux.glow.state.notready.retry = erneut versuchen
linux.glow.state.openfailed = Glow konnte gerade nicht geöffnet werden. versuch es in einem Moment noch einmal.
linux.glow.state.nolock = Glow lässt sich nicht öffnen: die Bildschirmsperre kann nicht geprüft werden. Details anzeigen
linux.glow.state.nolock.details = Details für den Support:
linux.glow.state.nolock.explain = Glow öffnet sich nur, wenn die App erkennen kann, ob dein Bildschirm gesperrt ist. so kann sich Glow schließen, wenn du den Bildschirm sperrst. auf diesem Computer konnte die App das nicht feststellen. Hilfe findest du unter { $url }.
linux.glow.state.nolock.notice = Glow lässt sich nicht öffnen, weil die App nicht erkennen kann, wann dein Bildschirm gesperrt ist. öffne die solstone-App und wähle Glow für Details.
linux.glow.state.savefailed.generic = ein Glow konnte auf diesem Gerät nicht gespeichert werden. versuch es in einem Moment noch einmal.
linux.glow.state.savefailed.storagefull = ein Glow konnte nicht gespeichert werden, weil der Speicher voll ist. gib auf diesem Gerät Speicherplatz frei und versuch es noch einmal.
linux.glow.state.sendconflict = ein Glow konnte nicht zu deinem Journal hinzugefügt werden und blieb auf diesem Gerät.
linux.health.synchealthwaiting = Zustand des Abgleichs: verbunden; wartet auf den Abgleich
linux.health.syncwaiting = Abgleich: verbunden; wartet auf den Abgleich
linux.pill.syncinglinger = wird abgeglichen
linux.pill.waitingunconfirmed = wartet auf den Abgleich
linux.screenshots.unreadable = { $folder } kann nicht gelesen werden.
linux.shell.browserroomfull = gerade kein Platz für weitere Browserseiten.
linux.shell.screenactivityfailed = Desktop-Aktivität konnte nicht gespeichert werden.
linux.shell.terminalrestarting = die Terminal-Annahme konnte nicht weiterlaufen.
linux.shell.terminaltmuxmissing = { $literal1 } konnte nicht gefunden werden.
linux.shell.terminalwaitinglegacy = solstone für { $literal1 } ist noch installiert.
linux.shell.withactivity = mit Aktivität
linux.technical.heldnote = auf diesem Computer zurückgehaltene Elemente konnten nicht zugestellt oder abgeschlossen werden. bei abgelehnten Elementen versucht es die App von selbst erneut. lösche hier ein Element nur dann, wenn du es nicht behalten willst.
linux.technical.removeconfirm = dieses zurückgehaltene Element von diesem Computer löschen? das lässt sich nicht rückgängig machen.
linux.technical.removefailed = dieses Element konnte gerade nicht gelöscht werden. versuch es in einem Moment noch einmal.
linux.technical.removing = wird gelöscht…
linux.tile.manage = in Kacheln verwalten
linux.tile.moreoptions = weitere Optionen
linux.tile.notice.busy = zu viele Kacheln sind in deinem Journal offen. schließe eine, die du nicht nutzt, oder versuch es später noch einmal.
linux.tile.notice.cantopenhere = Kacheln können auf diesem Computer nicht geöffnet werden.
linux.tile.notice.closed = diese Kachel wurde geschlossen. öffne sie erneut von Start aus, wenn sie noch dort ist.
linux.tile.notice.offline = dein Journal ist gerade nicht erreichbar. verbinde dich erneut, um diese Kachel zu öffnen.
linux.tile.reload = neu laden
linux.tile.reloadtile = Kachel neu laden
linux.tile.unpin = von Start entfernen
linux.tray.connectedwaitingunconfirmed = verbunden · wartet auf den Abgleich
linux.tray.connecting = wird verbunden…
linux.welcome.alert = verbinde dein Journal, um Hinweise von ihm zu erhalten.
linux.welcome.another = anderen Computer verwenden
linux.welcome.begin = lass uns mit dem Erinnern beginnen
linux.welcome.confirm = wenn du bestätigst, gehen deine wartenden Erinnerungen in dieses Journal.
linux.welcome.connect = dein Journal verbinden
linux.welcome.create = dein Journal erstellen
linux.welcome.demodevices = Geräte
linux.welcome.demonetwork = Netzwerk
linux.welcome.demopair = Gerät koppeln
linux.welcome.existing = ich habe schon ein Journal
linux.welcome.find = öffne das Dashboard deines Journals auf dem Computer, auf dem es läuft, oder auf einem bereits damit gekoppelten Gerät. auf einem Telefon starte über "mehr". scrolle in der Ansicht Netzwerk zu Geräte und wähle "Gerät koppeln".
linux.welcome.here = auf diesem Gerät
linux.welcome.intro = du kannst jetzt starten. deine Erinnerungen warten auf diesem Gerät, bis du dein Journal verbindest.
linux.welcome.legendbook = in deinem Journal
linux.welcome.legenddevice = auf diesem Gerät
linux.welcome.legendplay = Animation erneut abspielen
linux.welcome.linux = Linux
linux.welcome.local = deine Erinnerungen warten auf diesem Gerät, bis du dein Journal verbindest.
linux.welcome.mac = Mac
linux.welcome.range = verbinde zuerst dein Journal, damit du nur einmal wählen musst, wie weit es zurückgehen soll.
linux.welcome.save = deine Auswahl konnte auf diesem Gerät nicht gespeichert werden. versuch es noch einmal.
linux.welcome.service = starte die solstone-App von Start aus, um einen Kopplungslink zu nutzen.
linux.welcome.some = einige Erinnerungen warten auf diesem Gerät.
linux.welcome.title = willkommen bei solstone.
linux.welcome.unknown = dieses Gerät kann die volle Anzahl noch nicht anzeigen.
linux.welcome.waiting = { $count ->
    [one] { $formatted } Erinnerung wartet
   *[other] { $formatted } Erinnerungen warten
}
linux.welcome.where = zeig mir, wo
linux.welcome.windows = Windows
linux.window.audioactivityonly = schalte unter Bildschirm "nur Aktivität" aus, speichere die Einstellungen und starte die App neu.
linux.window.audiobreath = die solstone-App nimmt Ton für dein Journal entgegen, auch wenn Bildschirm aus ist.
linux.window.audioinputs = Mikrofon und Computerton
linux.window.audiounavailable = prüfe deine Toneinstellungen und schalte Audio dann aus und wieder ein.
linux.window.browserdiscard = wartende Browserseiten verwerfen
linux.window.browserdiscardcommit = Seiten verwerfen
linux.window.browserdiscardconfirm = Browserseiten, die noch darauf warten, in dein Journal zu gehen, werden von diesem Computer gelöscht.
linux.window.browserdiscarded = verworfen
linux.window.browserdiscardfailed = das Verwerfen konnte nicht abgeschlossen werden. was übrig ist, liegt weiterhin auf diesem Computer.
linux.window.browserroomfull = der Platz für Browserseiten auf diesem Computer ist voll. es kommen keine neuen Seiten herein, bis wartende Seiten in dein Journal gehen oder du sie verwirfst.
linux.window.screenactivityfailed = Desktop-Aktivität konnte auf diesem Computer nicht gespeichert werden. prüfe den freien Speicherplatz und wähle dann "erneut versuchen".
linux.window.screenloginunavailabledetail = es lässt sich nicht prüfen, welche Sitzung am Bildschirm aktiv ist. prüfe, ob { $literal1 } läuft, und wähle dann "erneut versuchen".
linux.window.screenunreachabledetail = deine Desktop-Sitzung ist nicht erreichbar. wähle "erneut versuchen", oder melde dich ab und wieder an.
linux.window.terminalrestarting = die Terminal-Annahme konnte nicht weiterlaufen. wähle "erneut versuchen".
linux.window.terminaltmuxmissing = { $literal1 } konnte auf diesem Computer nicht gefunden werden. installiere { $literal1 } und wähle dann "erneut versuchen".
linux.window.terminalwaitinglegacy = solstone für { $literal1 } ist noch installiert. führe { $literal2 } terminal on in einem Terminal aus, um es herüberzuholen.
linux.window.whatiswaiting = was wartet

linux.addmore.needsjournal = braucht ein Journal
linux.screenshots.missinggeneric = der Bildschirmfotos-Ordner ist nicht mehr auf diesem Computer.
linux.screenshots.unreadablegeneric = der Bildschirmfotos-Ordner kann nicht gelesen werden.
linux.welcome.back = ‹ zurück
linux.welcome.connectsubmit = verbinden
linux.welcome.startingdetail = die solstone-App wird gestartet, damit du einen Kopplungslink einfügen kannst.

linux.desktop.anothercopyisalreadyrunning = eine andere Instanz der solstone-App läuft bereits (sie hält { $busname }). deshalb wurde die neue Instanz nicht gestartet. um den Status der laufenden Instanz zu prüfen, führe diesen Befehl aus: { $statuscommand }
linux.doctor.warnfirefoxsnaprefusedaskagain = warn{ $ws1 }Firefox (snap){ $ws2 }du hast deinem Desktop untersagt, Firefox die solstone-App starten zu lassen, daher wird nichts von dort entgegengenommen. um erneut gefragt zu werden, führe aus:{ $ws3 }{ $command }
linux.window.startsatlogin = die solstone-App startet, wenn du dich an diesem Computer anmeldest.

linux.cli.cachedays = { $count ->
    [one] über { $count } Tag
   *[other] über { $count } Tage
    }

linux.cli.cachesegments = { $count ->
    [one] { $count } Segment
   *[other] { $count } Segmente
    }

linux.cli.cachesummary = { $ws1 }{ $segments } { $days }, { $size } MB

linux.cli.incompletesegments = { $count ->
    [one] { $ws1 }{ $count } unvollständiges Segment
   *[other] { $ws1 }{ $count } unvollständige Segmente
    }

linux.cli.startatlogin = die solstone-App bei der Anmeldung starten: on oder off

linux.cli.startatloginnotinstalled = die solstone-App ist auf diesem Computer noch nicht eingerichtet. { $literal1 } startet sie jetzt und bei der Anmeldung.

linux.copy.notesprogress = { $count ->
    [one] { $sent } von { $found } Notiz in deinem Journal
   *[other] { $sent } von { $found } Notizen in deinem Journal
    }

linux.copy.screenshotsprogress = { $count ->
    [one] { $done } von { $total } Bildschirmfoto in deinem Journal
   *[other] { $done } von { $total } Bildschirmfotos in deinem Journal
    }

linux.copy.thisstartsthesolstoneappnow = das startet die solstone-App jetzt. dieses Fenster allein zu öffnen startet die Annahme nicht.

linux.doctor.failedcount = { $count ->
    [one] { $count } fehlgeschlagen
   *[other] { $count } fehlgeschlagen
    }

linux.doctor.gstreamerelements = { $count ->
    [one] fehlendes { $literal1 }-Element: { $elements }; installiere die Plugin-Pakete { $literal2 } und good/base
   *[other] fehlende { $literal1 }-Elemente: { $elements }; installiere die Plugin-Pakete { $literal2 } und good/base
    }

linux.doctor.summary = { $ws1 }doctor: 10 Prüfungen, { $failed }, { $warnings }

linux.doctor.warningcount = { $count ->
    [one] { $count } Warnung
   *[other] { $count } Warnungen
    }

linux.folders.estdays = { $count ->
    [one] { $display } Tag
   *[other] { $display } Tage
    }

linux.folders.estsegments = { $count ->
    [one] ~{ $display } Segment
   *[other] ~{ $display } Segmente
    }

linux.folders.estthoughts = { $count ->
    [one] ~{ $display } Gedanke
   *[other] ~{ $display } Gedanken
    }

linux.folders.oncount = { $count ->
    [one] { $count } an
   *[other] { $count } an
    }

linux.folders.pageprogresscount = { $count ->
    [one] { $done } von { $total } Element in deinem Journal
   *[other] { $done } von { $total } Elementen in deinem Journal
    }

linux.folders.pausedcount = { $count ->
    [one] { $count } pausiert
   *[other] { $count } pausiert
    }

linux.folders.previewcontentcount = { $count ->
    [one] { $display } Datei mit Inhalt ({ $size })
   *[other] { $display } Dateien mit Inhalt ({ $size })
    }

linux.folders.previewmetacount = { $count ->
    [one] { $display } weitere Datei (nur Details)
   *[other] { $display } weitere Dateien (nur Details)
    }

linux.folders.previewspancount = { $count ->
    [one] { $display } Element · { $start } bis { $end }
   *[other] { $display } Elemente · { $start } bis { $end }
    }

linux.folders.tileprogresscount = { $count ->
    [one] { $folder } · { $display } von { $total } in deinem Journal
   *[other] { $folder } · { $display } von { $total } in deinem Journal
    }

linux.home.allpausedcount = { $count ->
    [one] pausiert ({ $display })
   *[other] pausiert ({ $display })
    }

linux.home.allrunningcount = { $count ->
    [one] läuft ruhig ({ $display })
   *[other] laufen ruhig ({ $display })
    }

linux.home.pausedcount = { $count ->
    [one] { $display } pausiert
   *[other] { $display } pausiert
    }

linux.home.runningcount = { $count ->
    [one] { $display } läuft ruhig
   *[other] { $display } laufen ruhig
    }

linux.home.runningpausedpair = { $running }, { $paused }

linux.import.filecount = { $count ->
    [one] { $count } Datei
   *[other] { $count } Dateien
    }

linux.import.progressqueued = { $count ->
    [one] { $sent } von { $total } · { $count } weitere wartet
   *[other] { $sent } von { $total } · { $count } weitere warten
    }

linux.import.readyinjournalcount = { $count ->
    [one] { $count } bereit in deinem Journal
   *[other] { $count } bereit in deinem Journal
    }

linux.import.reviewcount = { $count ->
    [one] { $count } bereit zum Prüfen
   *[other] { $count } bereit zum Prüfen
    }

linux.import.waitingcount = { $count ->
    [one] { $count } wartet
   *[other] { $count } warten
    }

linux.panel.pausedforminutes = { $count ->
    [one] pausiert für { $count } Minute. führe { $literal1 } resume aus, um die Pause früher zu beenden.
   *[other] pausiert für { $count } Minuten. führe { $literal1 } resume aus, um die Pause früher zu beenden.
    }

linux.pill.syncingcount = { $count ->
    [one] { $count } wird abgeglichen
   *[other] { $count } werden abgeglichen
    }

linux.pill.waitingcount = { $count ->
    [one] { $count } wartet
   *[other] { $count } warten
    }

linux.service.loginstartunchanged = der Start bei der Anmeldung konnte nicht geändert werden.

linux.shell.pauseminutesleft = { $count ->
    [one] pausiert, noch { $count } min
   *[other] pausiert, noch { $count } min
    }

linux.status.heldoldestdays = { $count ->
    [one] ältestes { $count } d
   *[other] ältestes { $count } d
    }

linux.status.heldsegments = { $count ->
    [one] Zurückgehalten: { $count } Segment nicht gesendet
   *[other] Zurückgehalten: { $count } Segmente nicht gesendet
    }

linux.status.heldsummary = { $held }, { $oldest }

linux.terminal.control.oldsegmentsheldcount = { $count ->
    [one] { $ws1 }{ $count } altes Segment zurückgehalten
   *[other] { $ws1 }{ $count } alte Segmente zurückgehalten
    }

linux.terminal.control.segmentsheldcount = { $count ->
    [one] { $ws1 }{ $count } Segment zurückgehalten
   *[other] { $ws1 }{ $count } Segmente zurückgehalten
    }

linux.terminal.control.segmentsunfinishedcount = { $count ->
    [one] { $ws1 }{ $count } unfertiges Segment wartet darauf, dass Terminal wieder läuft
   *[other] { $ws1 }{ $count } unfertige Segmente warten darauf, dass Terminal wieder läuft
    }

linux.terminal.control.segmentswaitingcount = { $count ->
    [one] { $ws1 }{ $count } Segment wartet auf den Upload
   *[other] { $ws1 }{ $count } Segmente warten auf den Upload
    }

linux.terminal.control.tmuxsegmentscount = { $count ->
    [one] { $ws1 }{ $count } Segment von solstone für { $literal2 } wartet auf den Upload
   *[other] { $ws1 }{ $count } Segmente von solstone für { $literal2 } warten auf den Upload
    }

linux.tray.connectedwaitingcount = { $count ->
    [one] verbunden · { $count } wartet
   *[other] verbunden · { $count } warten
    }

linux.tray.offlinewaitingcount = { $count ->
    [one] offline · { $count } wartet
   *[other] offline · { $count } warten
    }

linux.window.startatlogin = bei Anmeldung starten

linux.window.wontstartatlogin = die solstone-App startet nicht, wenn du dich an diesem Computer anmeldest. solange sie nicht läuft, nimmt sie nichts entgegen, auch nicht aus dem Terminal.

linux.folders.overlapfact.folder = überschneidet sich mit deinem Ordner "{ $name }".

linux.folders.overlapfact.obsidian = überschneidet sich mit deinem Obsidian-Vault ({ $name }).

linux.folders.overlapfact.screenshots = überschneidet sich mit deinem Ordner für Bildschirmfotos ({ $name }).

linux.folders.overlapheading.folder = dieser Ordner überschneidet sich mit deinem Ordner "{ $name }".

linux.folders.overlapheading.obsidian = dieser Ordner überschneidet sich mit deinem Obsidian-Vault ({ $name }).

linux.folders.overlapheading.screenshots = dieser Ordner überschneidet sich mit deinem Ordner für Bildschirmfotos ({ $name }).

linux.state.terminalrunning = läuft

linux.terminal.control.couldntusefolder = { $ws1 }{ $folder } konnte nicht verwendet werden: etwas darin war nicht lesbar

linux.terminal.control.finishing = wird abgeschlossen

linux.terminal.control.newterminalhistory = { $ws1 }neuer Terminal-Verlauf ab hier, und was schon in deinem Journal ist, bleibt

linux.terminal.reason.differentjournal = die alte App nutzte ein anderes Journal

linux.terminal.reason.forbidden = das Journal hat es nicht erlaubt

linux.terminal.reason.httpstatus = das Journal hat einen Fehler zurückgegeben

linux.terminal.reason.journaltooold = die Journal-Version ist zu alt

linux.terminal.reason.journalunreachable = Journal nicht erreichbar

linux.terminal.reason.nooldpairing = keine alte Kopplung gefunden

linux.terminal.reason.operationconflict = zwei Anfragen widersprechen sich

linux.terminal.reason.other = wird erneut versucht

linux.terminal.reason.paireddevicenotfound = die alte Kopplung wurde nicht gefunden

linux.terminal.reason.protocolunsupported = das Journal braucht eine Aktualisierung

linux.terminal.reason.replayforbidden = diese Anfrage wurde bereits verwendet

linux.terminal.reason.requestinvalid = Anfrage wurde nicht angenommen

linux.terminal.reason.selfreplacement = die alte App hat dieselbe Kopplung

linux.terminal.reason.targetconflict = die alte Kopplung wurde bereits ersetzt

linux.terminal.reason.twooldpairings = mehr als eine alte Kopplung gefunden

linux.terminal.state.stoppedbyitself = die Engine hat von selbst gestoppt

linux.terminal.takeover.stillrunning = solstone für { $literal1 } läuft noch.

linux.terminal.takeover.stillstopping = solstone für { $literal1 } wird noch beendet.

linux.terminal.takeover.wouldnotstop = solstone für { $literal1 } ließ sich nicht beenden.

linux.copy.markunavailablesecond = nicht verfügbar

linux.window.available = verfügbar

linux.service.keepsrunningafterlogout = die solstone-App läuft nach dem Abmelden weiter und startet, wenn dieser Computer startet. dafür hat sie Lingering für dein Konto eingeschaltet, sodass auch deine anderen Hintergrunddienste weiterlaufen. um Lingering auszuschalten: { $literal1 }

linux.service.stopsafterlogout = die solstone-App stoppt, wenn du dich von diesem Computer abmeldest, und bleibt nach einem Neustart aus, bis du dich anmeldest. damit sie weiterläuft: { $literal1 }

linux.window.exitfullscreen = Vollbild verlassen

linux.technical.delete = löschen

linux.shell.lateafternoon = guten Tag

linux.doctor.label.windows = App-Fenster

linux.doctor.windows.ok = die Prüfungen für Glow, Kacheln und das Journal-Fenster waren erfolgreich

linux.doctor.windows.other = doctor konnte nicht feststellen, ob Glow, Kacheln und das Journal-Fenster geöffnet werden können. Hilfe findest du unter { $url }

linux.doctor.windows.otherjournal = doctor konnte nicht feststellen, ob das Journal-Fenster geöffnet werden kann. Hilfe findest du unter { $url }

linux.doctor.windows.othertiles = doctor konnte nicht feststellen, ob Glow und Kacheln geöffnet werden können. Hilfe findest du unter { $url }

linux.glow.state.cantopenhere = Glow lässt sich auf diesem Computer noch nicht öffnen. Behebung anzeigen

linux.pill.refusedwaitingcount = { $count ->
    [one] erneut koppeln · { $count } wartet
   *[other] erneut koppeln · { $count } warten
}

linux.service.loginstartunchangeddetail = der Start bei der Anmeldung konnte nicht geändert werden: { $error }. prüfe mit { $literal1 } oder besuche { $literal2 }.

linux.terminal.control.couldntusefoldererror = { $ws1 }{ $folder } konnte nicht verwendet werden: { $error } (Details in { $record }; Hilfe: { $literal1 })

linux.terminal.reason.httpstatuscode = Journal lieferte Fehler { $code }

linux.terminal.reason.unknowncode = unbekannter Grund ({ $code })

linux.welcome.saveretrying = dieses Gerät konnte deine Auswahl noch nicht speichern. solange die solstone-App läuft, bleibt deine Auswahl wirksam, und die App versucht weiter, sie zu speichern.

linux.window.keptpartial = { $size } (teilweise)

linux.windows.blocked = die App konnte die Sandbox nicht starten, die Webinhalte vom Rest der App trennt. öffne in der solstone-App "dein Journal" und wähle "Status prüfen", um die Optionen zu sehen.

linux.windows.cantopen = das Journalfenster, Glow und Kacheln lassen sich gerade nicht öffnen.

linux.windows.fix = zur Behebung führe das im Terminal aus:

linux.windows.glowandtiles = Glow und Kacheln lassen sich gerade nicht öffnen.

linux.windows.journalonly = dein Journal lässt sich gerade nicht in einem eigenen Fenster öffnen.

linux.windows.missing = nicht auf diesem Computer vorhanden: { $names }

linux.windows.notice = Glow und Kacheln lassen sich gerade nicht öffnen. öffne "dein Journal" in der solstone-App oder führe { $command } für Details im Terminal aus.

linux.windows.unknownpackage = zur Behebung installiere über deine Paketverwaltung die Pakete, die das Fehlende enthalten.

linux.cli.autofailed = die App konnte deine Einstellungen für automatische Aktualisierungen nicht bestätigen. melde dich in deiner Desktop-Sitzung an und führe solstone-linux update --automatic status aus. Hilfe findest du unter support.solstone.app.

linux.cli.autoinactive = automatische Aktualisierungen sind an, aber die tägliche Prüfung ist nicht eingeplant. um sie wieder einzurichten, führe solstone-linux update --automatic on im Terminal aus.

linux.cli.automatic = automatische Aktualisierungen für die eigenständig installierte App prüfen oder ändern

linux.cli.autooff = automatische Aktualisierungen sind aus. um sie einzuschalten, führe solstone-linux update --automatic on im Terminal aus.

linux.cli.autoon = automatische Aktualisierungen sind an. die App prüft einmal täglich. um sie auszuschalten, führe solstone-linux update --automatic off im Terminal aus.

linux.cli.autopaused = automatische Aktualisierungen wurden nach zwei fehlgeschlagenen Versuchen pausiert. um die täglichen Prüfungen fortzusetzen, führe solstone-linux update --automatic on im Terminal aus.

linux.cli.autounavailable = dieser Befehl funktioniert, wenn das solstone-Installationsprogramm nur die App in deinem Home-Verzeichnis eingerichtet hat. wenn es auch dein Journal eingerichtet hat, führe solstone update --automatic status aus.

linux.windows.approve = Genehmigung anfordern

linux.windows.cancelled = die Einrichtung wurde abgebrochen. du kannst es hier später noch einmal versuchen.

linux.windows.checking = die Fenster werden geprüft…

linux.windows.damaged = die App konnte ihre Einrichtungsdateien nicht überprüfen. aktualisiere die solstone-App und versuch es noch einmal. Hilfe findest du unter support.solstone.app.

linux.windows.failed = die App konnte die Einrichtung nicht abschließen. wähle "Status prüfen", um es erneut zu versuchen. Hilfe findest du unter support.solstone.app.

linux.windows.incomplete = die Einrichtung wurde für dein Linux-Benutzerkonto nicht abgeschlossen. wähle "Status prüfen", um es erneut zu versuchen.

linux.windows.inlineall = das Journalfenster, Glow und Kacheln lassen sich gerade nicht öffnen.

linux.windows.inlinejournal = dein Journal lässt sich gerade nicht in einem eigenen Fenster öffnen.

linux.windows.missingtools = auf diesem Computer fehlt etwas, das die App für die Einrichtung benötigt. bitte jemanden mit Administratorrechten um Hilfe. Details findest du unter support.solstone.app.

linux.windows.newer = auf diesem Computer ist eine neuere Version des Fensterdiensts installiert. aktualisiere die solstone-App und wähle dann "Status prüfen".

linux.windows.noadmin = Linux konnte keine Genehmigung einholen. bitte jemanden mit Administratorrechten um Hilfe und versuch es hier noch einmal.

linux.windows.offer = dieser Computer benötigt eine Berechtigung, um Webinhalte vom Rest der App getrennt zu halten. du kannst die App weiter verwenden und dein Journal im Browser öffnen.

linux.windows.options = Fenster einrichten

linux.windows.pending = wartet darauf, dass Linux die Einrichtung abschließt…

linux.windows.permission = jemand mit Administratorrechten kann erlauben, dass die App diese Fenster für dein Linux-Benutzerkonto sicher startet. Linux fragt nach Genehmigung für dpkg. das installiert einen Systemdienst, der die signierten App-Dateien bei Bedarf prüft.

linux.windows.ready = die Fenster haben ihre Prüfungen bestanden. wähle "dein Journal öffnen" oder versuch es noch einmal mit Glow oder deiner Kachel.

linux.windows.remove = jemand mit Administratorrechten kann solstone-window-service entfernen. dadurch werden die Fenster, die diesen Dienst nutzen, für alle auf diesem Computer geschlossen.

linux.windows.servicefailed = der Dienst, der diese Fenster startet, hat seine Prüfung nicht bestanden. wähle "Status prüfen", um es erneut zu versuchen. Hilfe findest du unter support.solstone.app.

linux.windows.unavailable = die App kann diese Fenster auf diesem Computer gerade nicht einrichten. du kannst dein Journal weiterhin in deinem Browser verwenden. Hilfe findest du unter support.solstone.app.

linux.windows.updates = deine App bleibt in deinem Home-Verzeichnis. normale Aktualisierungen fragen nicht erneut nach.

linux.windows.waiting = es wird geprüft, was diese Fenster benötigen…

linux.folders.software.confirmaction = übernehmen

linux.folders.software.confirmbody = alles darin, was den gewählten Typen und dem Zeitraum entspricht, wird in dein Journal übernommen. das können tausende Dateien sein, und sie bleiben dort, wenn du das später ausschaltest.

linux.folders.software.confirmtitle = Softwarepakete übernehmen?

linux.folders.software.heading = Softwarepakete

linux.folders.software.leftout = ausgelassene Softwarepakete

linux.folders.software.offnote = Toolkits, Code-Bibliotheken und Build-Ausgaben sind meist nicht deine eigene Arbeit und bleiben daher ausgelassen, sofern du das nicht einschaltest.

linux.folders.software.onnote = Toolkits, Code-Bibliotheken und Build-Ausgaben werden ebenfalls übernommen, aber nur, was den gewählten Typen und dem Zeitraum entspricht.

linux.folders.software.showall = alle { $count } anzeigen

linux.folders.software.staysnote = was schon in deinem Journal ist, bleibt dort.

linux.folders.software.toggle = Softwarepakete übernehmen

linux.home.screenlockunseen = die App kann nicht erkennen, wann dein Bildschirm gesperrt ist, daher stoppt das Sperren die Bildschirm-Annahme, die Desktop-Aktivität oder die Browser-Annahme nicht.

linux.local.home = gib deinen Erinnerungen ein Zuhause

linux.local.homeconnected = dein Journal ist verbunden

linux.local.homefilling = deine Erinnerungen gehen ins Journal

linux.local.homeinvite = schalte jederzeit eine Quelle ein. was hereinkommt, wartet auf diesem Gerät, bis du dein Journal verbindest.

linux.local.homeleft = { $count ->
    [one] { $formatted } geht noch ins Journal
   *[other] { $formatted } gehen noch ins Journal
}

linux.local.homewaiting = { $count ->
    [one] { $formatted } Erinnerung wartet auf dein Journal
   *[other] { $formatted } Erinnerungen warten auf dein Journal
}

linux.local.homewaitingline = sobald dein Journal verbunden ist, geht alles, was wartet, hinein.

linux.window.takeoutphotos.setupabove = verbinde dein Journal oben unter "Exporte finden", um Google Takeout-Fotos zu scannen.

linux.window.terminalbreath = die solstone-App nimmt nur deine { $literal1 }-Sitzungen auf diesem Computer entgegen, auch die per { $literal2 }. alles, was die App aus diesen Sitzungen entgegennimmt, geht in dein Journal.

linux.window.nothingwaitingtosync = nichts wartet auf den Abgleich
