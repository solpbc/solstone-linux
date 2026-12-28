linux.cli.agreewithoutbeingasked = विचारल्याशिवाय मान्य करा

linux.cli.anothercopyofthesolstoneappisalreadyrunning = या लॉग-इनसाठी solstone ॲपची दुसरी प्रत आधीच सुरू आहे, त्यामुळे ही प्रत सुरू झाली नाही. दुसरी प्रत थांबवा, मग पुन्हा प्रयत्न करा.

linux.cli.autofailed = ॲपला तुमच्या ऑटोमॅटिक अपडेट सेटिंग्जची खात्री करता आली नाही. तुमच्या डेस्कटॉपवर लॉग इन करा आणि solstone-linux update --automatic status चालवा. मदतीसाठी support.solstone.app ला भेट द्या.

linux.cli.autoinactive = ऑटोमॅटिक अपडेट चालू आहेत, पण रोजची तपासणी शेड्यूल केलेली नाही. ती पुन्हा सेट अप करण्यासाठी टर्मिनलमध्ये solstone-linux update --automatic on चालवा.

linux.cli.automatic = स्वतंत्रपणे इंस्टॉल केलेल्या ॲपसाठी ऑटोमॅटिक अपडेट तपासा किंवा बदला

linux.cli.autooff = ऑटोमॅटिक अपडेट बंद आहेत. ते चालू करण्यासाठी टर्मिनलमध्ये solstone-linux update --automatic on चालवा.

linux.cli.autoon = ऑटोमॅटिक अपडेट चालू आहेत. ॲप दिवसातून एकदा तपासते. ते बंद करण्यासाठी टर्मिनलमध्ये solstone-linux update --automatic off चालवा.

linux.cli.autopaused = दोन अयशस्वी प्रयत्नांनंतर ऑटोमॅटिक अपडेट पॉज केले आहेत. रोजच्या तपासण्या पुन्हा सुरू करण्यासाठी टर्मिनलमध्ये solstone-linux update --automatic on चालवा.

linux.cli.autounavailable = जेव्हा solstone इंस्टॉलरने तुमच्या होम फोल्डरमध्ये फक्त ॲप सेट अप केले असेल तेव्हाच ही कमांड काम करते. जर त्याने तुमचे जर्नलही सेट अप केले असेल, तर solstone update --automatic status चालवा.

linux.cli.browserendpointisnottrusted = ब्राउझर एंडपॉइंट विश्वासार्ह नाही

linux.cli.cachedays = { $count ->
    [one] { $count } दिवसात
   *[other] { $count } दिवसांत
}

linux.cli.cachesegments = { $count ->
    [one] { $count } भाग
   *[other] { $count } भाग
}

linux.cli.cachesummary = { $ws1 }{ $segments } { $days }, { $size } MB

linux.cli.cachex = कॅशे:{ $ws1 }{ $value1 }

linux.cli.cachexnotcreatedyet = कॅशे:{ $ws1 }{ $value1 } (अजून तयार केलेला नाही)

linux.cli.commandoutputexceededitsbound = कमांडचे आउटपुट मर्यादेबाहेर गेले

linux.cli.commandtimedout = कमांडची वेळ संपली

linux.cli.configupdateerrorx = कॉन्फिगरेशन अपडेट त्रुटी: { $error }

linux.cli.configx = कॉन्फिगरेशन: { $value1 }

linux.cli.confirmyourjournalsmarkexitcodes0pairedand = तुमच्या जर्नलच्या खुणेची पुष्टी करा.{ $ws1 }एक्झिट कोड:{ $ws2 }0{ $ws3 }पेअर होऊन पुष्टी झाली, किंवा आधीच पुष्टी झाली आहे{ $ws4 }1{ $ws5 }पेअर केलेले नाही, काहीही बदलले नाही, किंवा टर्मिनल नाही{ $ws6 }2{ $ws7 }वापरातील त्रुटी{ $ws8 }5{ $ws9 }रोखून ठेवले

linux.cli.couldnotdiscardthebrowserpagesx = ब्राउझरची पेज टाकून देता आली नाहीत: { $error }

linux.cli.couldnotstartx = सुरू करता आले नाही: { $error }

linux.cli.couldntkeepthatlinkforthe = विंडोसाठी ती लिंक ठेवता आली नाही: { $error }

linux.cli.credentialabsent = क्रेडेंशियल उपलब्ध नाही

linux.cli.discardfailed = टाकून देणे अयशस्वी

linux.cli.discardreplytoolarge = टाकून देण्याचा प्रतिसाद खूप मोठा आहे

linux.cli.discardwaitingbrowserpages = प्रतीक्षेत असलेली ब्राउझरची पेज टाकून द्या

linux.cli.drawcursor = कर्सर दाखवा

linux.cli.editsettings = सेटिंग्ज संपादित करा

linux.cli.enterapositiveinteger = धन पूर्णांक टाका.

linux.cli.enteryorn = { $literal1 } किंवा { $literal2 } टाका.

linux.cli.erroreditingsettingsx = सेटिंग्ज संपादित करताना त्रुटी: { $error }

linux.cli.errorx = त्रुटी: { $error }

linux.cli.howmanyminutestopausefordefaultuntilyouresu = किती मिनिटे पॉज करायचे (डीफॉल्ट: तुम्ही पुन्हा सुरू करेपर्यंत)

linux.cli.incompletesegments = { $count ->
    [one] { $ws1 }{ $count } अपूर्ण भाग
   *[other] { $ws1 }{ $count } अपूर्ण भाग
}

linux.cli.installgnomeandkwinactivityhelperassets = { $command1 } आणि { $command2 } ॲक्टिव्हिटी हेल्पर फाइल इंस्टॉल करा

linux.cli.installsystemduserservice = systemd युजर सर्व्हिस इंस्टॉल करा

linux.cli.invaliddiscardreply = टाकून देण्याचा प्रतिसाद अवैध आहे

linux.cli.journalversionx = जर्नलची आवृत्ती: { $version-str }

linux.cli.linkedprivatestateisalreadyinuse = लिंक केलेली अंतर्गत स्थिती आधीच वापरात आहे

linux.cli.missingexecutabledirectory = एक्झिक्युटेबल फाइलची डिरेक्टरी गहाळ आहे

linux.cli.moveexistingsolstonetmuxinto = आधीचे solstone for { $command0 } या ॲपमध्ये हलवा

linux.cli.nosessionbussothereisnodesktoptosetupx = सेशन बस नाही, त्यामुळे सेट अप करण्यासाठी डेस्कटॉप नाही: { $error }

linux.cli.notset = (सेट केलेले नाही)

linux.cli.pairthisdevicewithyourjournal = हे डिव्हाइस तुमच्या जर्नलशी पेअर करा

linux.cli.pairthisdevicewithyourjournalexitcodes0pair = हे डिव्हाइस तुमच्या जर्नलशी पेअर करा.{ $ws1 }एक्झिट कोड:{ $ws2 }0{ $ws3 }पेअर होऊन पुष्टी झाली, किंवा आधीच पुष्टी झाली आहे{ $ws4 }1{ $ws5 }पेअर केलेले नाही, काहीही बदलले नाही, किंवा टर्मिनल नाही{ $ws6 }2{ $ws7 }वापरातील त्रुटी{ $ws8 }5{ $ws9 }रोखून ठेवले

linux.cli.pauseintake = डेटा घेणे पॉज करा

linux.cli.resumeintake = डेटा घेणे पुन्हा सुरू करा

linux.cli.screenaudiodesktopactivityoff = स्क्रीन, ऑडिओ आणि डेस्कटॉपवरील ॲक्टिव्हिटी: on किंवा off

linux.cli.segmentdurationinsecondsdefault300 = भागाचा कालावधी सेकंदांत (डीफॉल्ट: 300)

linux.cli.segmentintervalseconds = भागाचा कालावधी (सेकंदांत)

linux.cli.servicex = { $ws1 }सर्व्हिस: { $value1 }

linux.cli.settingsboolprompt = { $label } [{ $answer }]:{ $ws1 }

linux.cli.settingsintprompt = { $label } [{ $current }]:{ $ws1 }

linux.cli.settingssavedtox = { $ws1 }सेटिंग्ज { $value1 } येथे सेव्ह केल्या

linux.cli.setupappalreadyrunning = solstone ॲप सुरू असल्याने सेटअप सुरू करता आले नाही. आधी solstone ॲप थांबवा आणि पुन्हा प्रयत्न करा. कोणतेही इनपुट वापरले नाही. ॲपची स्थिती, कॉन्फिगरेशन आणि अंतर्गत स्थिती बदललेली नाही.

linux.cli.setupconfigfailed = solstone ॲपला त्याचे कॉन्फिगरेशन सुरक्षितपणे अपडेट करता न आल्यामुळे पेअरिंगपूर्वीच सेटअप अयशस्वी झाले.

linux.cli.setupconnectionfailed = सेटअप अयशस्वी: solstone ॲप तुमच्या जर्नलशी कनेक्ट होऊ शकले नाही.

linux.cli.setupfailedx = सेटअप अयशस्वी: { $error }

linux.cli.setupthegnomepaneliconwherepauseandresumel = { $command1 } पॅनेल आयकन सेट अप करा, जिथे पॉज आणि पुन्हा सुरू करण्याचे पर्याय असतात

linux.cli.showstatus = स्थिती दाखवा

linux.cli.showwhetherterminaliswhat = टर्मिनल चालू आहे का आणि ते काय करत आहे ते दाखवा

linux.cli.showyourappandjournalversions = तुमच्या ॲप आणि जर्नलच्या आवृत्त्या दाखवा

linux.cli.startatlogin = solstone ॲप लॉग इन केल्यावर सुरू करा: on किंवा off

linux.cli.startatloginnotinstalled = solstone ॲप अजून या कॉम्प्युटरवर चालण्यासाठी सेट अप केलेले नाही. { $literal1 } ते आता आणि तुम्ही लॉग इन कराल तेव्हा सुरू करते.

linux.cli.startpaused = पॉज स्थितीत सुरू करा

linux.cli.startupcouldnotcontinuebecausethesolstoneapp = solstone ॲपला मागील फेरीची सिंक स्थिती साफ करता न आल्यामुळे सुरू करता आले नाही. solstone ॲप त्याचा लोकल डेटा लिहू शकते याची खात्री करा, मग पुन्हा प्रयत्न करा.

linux.cli.startupcouldnotcontinuebecausethesolstoneapp2 = solstone ॲपला त्याचा लोकल डेटा सुरक्षितपणे तयार करता न आल्यामुळे सुरू करता आले नाही. solstone ॲप त्याचा लोकल डेटा लिहू शकते याची खात्री करा, मग पुन्हा प्रयत्न करा.

linux.cli.streamnamedefaultstohostnamederived = स्ट्रीमचे नाव (डीफॉल्ट: होस्टनेमवरून तयार केलेले)

linux.cli.streamx = स्ट्रीम: { $stream }

linux.cli.terminaloffstatus = टर्मिनल: { $command3 } किंवा status

linux.cli.thesetakeeffectthenexttimethesolstoneappsta = हे बदल पुढच्या वेळी solstone ॲप सुरू झाल्यावर लागू होतील.

linux.cli.thesolstoneappforlinuxtakesinwhatyousharew = linux साठी solstone ॲप तुम्ही त्याच्यासोबत जे शेअर करता ते घेते, आणि ते सर्व तुमच्या जर्नलमध्ये जाते. solstone चा भाग.

linux.cli.turnterminal = टर्मिनल चालू करा

linux.cli.turnterminaloff = टर्मिनल बंद करा

linux.cli.uninstallsystemduserservice = systemd युजर सर्व्हिस अनइंस्टॉल करा

linux.cli.verifyinstallprerequisites = इंस्टॉलेशनच्या पूर्वअटी पडताळा

linux.cli.windowscopeexitedx = विंडो स्कोप बंद झाला: { $status }

linux.health.idleconfirmingwithyourjournal = प्रतीक्षेत, तुमच्या जर्नलशी पुष्टी करत आहे

linux.health.idleconnected = प्रतीक्षेत, कनेक्ट झाले

linux.health.idleconnecting = प्रतीक्षेत, कनेक्ट होत आहे

linux.health.idleconnectionunavailableheldonthisdevice = प्रतीक्षेत, कनेक्शन उपलब्ध नाही (या डिव्हाइसवर ठेवले आहे)

linux.health.idleconnectionunavailableheldonthisdevice2 = प्रतीक्षेत, कनेक्शन उपलब्ध नाही, या डिव्हाइसवर ठेवले आहे

linux.health.idlenostatus = प्रतीक्षेत, स्थिती नाही

linux.health.idleofflineheldonthisdevice = प्रतीक्षेत, ऑफलाइन (या डिव्हाइसवर ठेवले आहे)

linux.health.idleofflineheldonthisdevice2 = प्रतीक्षेत, ऑफलाइन, या डिव्हाइसवर ठेवले आहे

linux.health.idlepairagain = प्रतीक्षेत, पुन्हा पेअर करा

linux.health.idlepairingnotsaved = प्रतीक्षेत, पेअरिंग सेव्ह झाले नाही

linux.health.idlepairingrequired = प्रतीक्षेत, पेअरिंग आवश्यक आहे

linux.health.idlepairingunsafe = प्रतीक्षेत, पेअरिंग असुरक्षित

linux.health.idlesyncing = प्रतीक्षेत, सिंक होत आहे

linux.health.idlesyncuptodate = प्रतीक्षेत, सिंक अद्ययावत आहे

linux.health.idleupdaterequired = प्रतीक्षेत, अपडेट आवश्यक आहे

linux.health.journalmark = तुमचे जर्नल:{ $ws1 }{ $paired }

linux.health.markclaim = { $spoken }{ $ws1 }({ $claim })

linux.health.markclaimed = स्वतः सांगितलेली, पडताळलेली नाही

linux.health.n0pending = 0 बाकी

linux.health.noidentitypresented = ओळख दाखवली नाही

linux.health.onconfirmingwithyourjournal = चालू, तुमच्या जर्नलशी पुष्टी करत आहे

linux.health.onconnected = चालू, कनेक्ट झाले

linux.health.onconnecting = चालू, कनेक्ट होत आहे

linux.health.onconnectionunavailableheldonthisdevice = चालू, कनेक्शन उपलब्ध नाही (या डिव्हाइसवर ठेवले आहे)

linux.health.onconnectionunavailableheldonthisdevice2 = चालू, कनेक्शन उपलब्ध नाही, या डिव्हाइसवर ठेवले आहे

linux.health.onnostatus = चालू, स्थिती नाही

linux.health.onofflineheldonthisdevice = चालू, ऑफलाइन (या डिव्हाइसवर ठेवले आहे)

linux.health.onofflineheldonthisdevice2 = चालू, ऑफलाइन, या डिव्हाइसवर ठेवले आहे

linux.health.onpairagain = चालू, पुन्हा पेअर करा

linux.health.onpairingnotsaved = चालू, पेअरिंग सेव्ह झाले नाही

linux.health.onpairingrequired = चालू, पेअरिंग आवश्यक आहे

linux.health.onpairingunsafe = चालू, पेअरिंग असुरक्षित

linux.health.onsyncing = चालू, सिंक होत आहे

linux.health.onsyncuptodate = चालू, सिंक अद्ययावत आहे

linux.health.onupdaterequired = चालू, अपडेट आवश्यक आहे

linux.health.pendingunconfirmed = बाकी, पुष्टी झालेली नाही

linux.health.sighting = { $header }:{ $ws1 }काय प्रतिसाद दिला:{ $ws2 }{ $answer }{ $ws3 }{ $paired }{ $footer }

linux.health.syncconfirmingwithyourjournal = सिंक: तुमच्या जर्नलशी पुष्टी करत आहे

linux.health.syncconnecteduptodate = सिंक: कनेक्ट झाले, अद्ययावत आहे

linux.health.syncconnecting = सिंक: कनेक्ट होत आहे

linux.health.syncconnectingwaitwhilethisdeviceconnectstoy = सिंक: कनेक्ट होत आहे. हे डिव्हाइस तुमच्या जर्नलशी कनेक्ट होईपर्यंत थांबा

linux.health.syncconnectionunavailableheldonthisdevice = सिंक: कनेक्शन उपलब्ध नाही. या डिव्हाइसवर ठेवले आहे

linux.health.syncconnectionunavailableheldonthisdevicerest = सिंक: कनेक्शन उपलब्ध नाही. या डिव्हाइसवर ठेवले आहे. solstone ॲप रीस्टार्ट करा. समस्या सुरू राहिल्यास, हे डिव्हाइस पुन्हा पेअर करा

linux.health.syncconnectionunavailablerestartthesolstoneapp = सिंक: कनेक्शन उपलब्ध नाही. solstone ॲप रीस्टार्ट करा. समस्या सुरू राहिल्यास, हे डिव्हाइस पुन्हा पेअर करा

linux.health.synchealthconnectingwaitwhilethisdeviceconnec = सिंक स्थिती: कनेक्ट होत आहे. हे डिव्हाइस तुमच्या जर्नलशी कनेक्ट होईपर्यंत थांबा

linux.health.synchealthconnectionunavailablerestartthesolst = सिंक स्थिती: कनेक्शन उपलब्ध नाही. solstone ॲप रीस्टार्ट करा. समस्या सुरू राहिल्यास, हे डिव्हाइस पुन्हा पेअर करा

linux.health.synchealthofflineheldonthisdevicewillretry = सिंक स्थिती: ऑफलाइन. या डिव्हाइसवर ठेवले आहे. पुन्हा प्रयत्न केला जाईल

linux.health.synchealthpairingnotsavedfixthisdevicespair = सिंक स्थिती: पेअरिंग सेव्ह झाले नाही. या डिव्हाइसच्या पेअरिंग परवानग्या दुरुस्त करा, मग solstone ॲप रीस्टार्ट करा

linux.health.synchealthpairingunsaferepairthisdevicespair = सिंक स्थिती: पेअरिंग असुरक्षित. या डिव्हाइसचे पेअरिंग दुरुस्त करा आणि solstone ॲप रीस्टार्ट करा

linux.health.synchealthpairthisdevicewithyourjournal = सिंक स्थिती: हे डिव्हाइस तुमच्या जर्नलशी पेअर करा

linux.health.synchealthpairthisdevicewithyourjournalagain = सिंक स्थिती: हे डिव्हाइस तुमच्या जर्नलशी पुन्हा पेअर करा

linux.health.synchealthupdaterequiredupdatethesolstoneapp = सिंक स्थिती: अपडेट आवश्यक आहे. solstone ॲप अपडेट करा

linux.health.synchealthwaiting = सिंक स्थिती: कनेक्ट झाले. सिंक होण्याच्या प्रतीक्षेत

linux.health.synchealthwaitwhilethisdeviceconfirmswithyou = सिंक स्थिती: हे डिव्हाइस तुमच्या जर्नलशी पुष्टी करेपर्यंत थांबा

linux.health.synchealthyourjournalisreceivingnotconfirmed = सिंक स्थिती: सिंक होत आहे. तुमच्या जर्नलने अजून पुष्टी केलेली नाही

linux.health.syncingfallback = सिंक होत आहे…

linux.health.syncnostatus = सिंक: स्थिती नाही

linux.health.syncnostatusfromthesolstoneapprightnow = सिंक: आत्ता solstone ॲपकडून कोणतीही स्थिती नाही

linux.health.syncnostatusthesolstoneappisnotrunningorha = सिंक: स्थिती नाही. solstone ॲप सुरू नाही, किंवा अजून स्थिती नाही

linux.health.syncofflineheldonthisdevicewillretry = सिंक: ऑफलाइन. या डिव्हाइसवर ठेवले आहे. पुन्हा प्रयत्न केला जाईल

linux.health.syncofflinewillretry = सिंक: ऑफलाइन. पुन्हा प्रयत्न केला जाईल

linux.health.syncpairagain = सिंक: पुन्हा पेअर करा

linux.health.syncpairagainpairthisdevicewithyourjournala = सिंक: पुन्हा पेअर करा. हे डिव्हाइस तुमच्या जर्नलशी पुन्हा पेअर करा

linux.health.syncpairingnotsaved = सिंक: पेअरिंग सेव्ह झाले नाही

linux.health.syncpairingnotsavedfixthisdevicespairingper = सिंक: पेअरिंग सेव्ह झाले नाही. या डिव्हाइसच्या पेअरिंग परवानग्या दुरुस्त करा, मग solstone ॲप रीस्टार्ट करा

linux.health.syncpairingrequired = सिंक: पेअरिंग आवश्यक आहे

linux.health.syncpairingrequiredpairthisdevicewithyourjou = सिंक: पेअरिंग आवश्यक आहे. हे डिव्हाइस तुमच्या जर्नलशी पेअर करा

linux.health.syncpairingunsafe = सिंक: पेअरिंग असुरक्षित

linux.health.syncpairingunsaferepairthisdevicespairingand = सिंक: पेअरिंग असुरक्षित. या डिव्हाइसचे पेअरिंग दुरुस्त करा आणि solstone ॲप रीस्टार्ट करा

linux.health.syncpairthisdevicewithyourjournal = सिंक: हे डिव्हाइस तुमच्या जर्नलशी पेअर करा

linux.health.syncpairthisdevicewithyourjournalagain = सिंक: हे डिव्हाइस तुमच्या जर्नलशी पुन्हा पेअर करा

linux.health.syncprogress = सिंक: { $progress }

linux.health.syncsyncingyourjournalisreceivingnotconfirmed = सिंक: सिंक होत आहे. तुमच्या जर्नलने अजून पुष्टी केलेली नाही

linux.health.syncupdaterequiredupdatethesolstoneapp = सिंक: अपडेट आवश्यक आहे. solstone ॲप अपडेट करा

linux.health.syncupdatethesolstoneapp = सिंक: solstone ॲप अपडेट करा

linux.health.syncuptodate = सिंक: अद्ययावत आहे

linux.health.syncwaiting = सिंक: कनेक्ट झाले. सिंक होण्याच्या प्रतीक्षेत

linux.health.syncwaitwhilethisdeviceconfirmswithyourjourn = सिंक: हे डिव्हाइस तुमच्या जर्नलशी पुष्टी करेपर्यंत थांबा

linux.health.syncwaitwhilethisdeviceconnectstoyourjournal = सिंक: हे डिव्हाइस तुमच्या जर्नलशी कनेक्ट होईपर्यंत थांबा

linux.health.thesolstoneappisnotrunningorhasnostatusyet = solstone ॲप सुरू नाही, किंवा अजून स्थिती नाही

linux.health.unknownjournalseenatx = { $address } येथे अज्ञात जर्नल आढळले

linux.health.unknownjournalseenthroughtherelay = रिलेमार्फत अज्ञात जर्नल आढळले

linux.health.uptodateat = सिंक स्थिती: { $timestamp } पर्यंत अद्ययावत

linux.health.waitingforyoutoconfirmyourjournalsmarknothi = तुमच्या जर्नलच्या खुणेची तुम्ही पुष्टी करण्याची प्रतीक्षा आहे. तुम्ही पुष्टी करेपर्यंत प्रतीक्षेत असलेले काहीही तुमच्या जर्नलमध्ये जात नाही.{ $ws1 }तयार झाल्यावर हे चालवा: { $literal2 }

linux.tray.aboutsolstone = solstone विषयी माहिती

linux.tray.cachexmb = कॅशे: { $value1 } MB

linux.tray.cantcheckwhichsessionisinfront = कोणते सेशन समोर आहे ते तपासता येत नाही

linux.tray.cantreachyourdesktop = तुमच्या डेस्कटॉपशी संपर्क होत नाही

linux.tray.connectedallcaughtup = कनेक्ट झाले · सर्व अद्ययावत आहे

linux.tray.connectedwaitingcount = { $count ->
    [one] कनेक्ट झाले · { $count } प्रतीक्षेत
   *[other] कनेक्ट झाले · { $count } प्रतीक्षेत
}

linux.tray.connectedwaitingunconfirmed = कनेक्ट झाले · सिंक होण्याच्या प्रतीक्षेत

linux.tray.connecting = कनेक्ट होत आहे…

linux.tray.idlescreeninactive = प्रतीक्षेत (स्क्रीन वापरात नाही)

linux.tray.n15minutes = 15 मिनिटे

linux.tray.n1hour = 1 तास

linux.tray.n30minutes = 30 मिनिटे

linux.tray.notpaired = पेअर केलेले नाही

linux.tray.notrunning = सुरू नाही

linux.tray.offlinewaitingcount = { $count ->
    [one] ऑफलाइन · { $count } प्रतीक्षेत
   *[other] ऑफलाइन · { $count } प्रतीक्षेत
}

linux.tray.openjournal = जर्नल उघडा

linux.tray.opensettings = सेटिंग्ज उघडा

linux.tray.pausedxmremaining = { $count ->
    [one] पॉज केले ({ $count } मिनिट बाकी)
   *[other] पॉज केले ({ $count } मिनिटे बाकी)
}

linux.tray.quitsolstone = solstone बंद करा

linux.tray.resume = पुन्हा सुरू करा

linux.tray.resumexmremaining = { $count ->
    [one] पुन्हा सुरू करा ({ $count } मिनिट बाकी)
   *[other] पुन्हा सुरू करा ({ $count } मिनिटे बाकी)
}

linux.tray.screenintakecantstart = स्क्रीनवरील डेटा घेणे सुरू होऊ शकत नाही

linux.tray.screenintakecouldntstart = स्क्रीनवरील डेटा घेणे सुरू करता आले नाही

linux.tray.screenneedsattention = स्क्रीनकडे लक्ष देण्याची गरज आहे

linux.tray.screensharingnotallowed = स्क्रीन शेअरिंगला अनुमती दिली नाही

linux.tray.tooltip = { $status }{ $break }{ $health }

linux.tray.untiliresume = मी पुन्हा सुरू करेपर्यंत

linux.tray.waitingforscreenintake = स्क्रीनवरील डेटा घेण्याच्या प्रतीक्षेत

linux.tray.waitingforyourdesktop = तुमच्या डेस्कटॉपची प्रतीक्षा करत आहे

linux.tray.waitingnoneofyoursessionsisinfront = प्रतीक्षेत (तुमचे कोणतेही सेशन समोर नाही)

linux.tray.waitingyoursessionisntinfront = प्रतीक्षेत (तुमचे सेशन समोर नाही)
