; Cloud Zap — Inno Setup Installer Script (100% Native Windows Desktop App)
; No Electron, no WebView2, no browser engine.

#define MyAppName "Cloud Zap"
#define MyAppVersion "0.3.6"
#define MyAppPublisher "Heber Freitas - PriceDEV"
#define MyAppExeName "cloud-zap.exe"

[Setup]
AppId={{8F9C4E12-7A3B-4D1F-9E2A-5C6D8B1A2E4F}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
OutputDir=..\..\dist
OutputBaseFilename=CloudZap-Setup
SetupIconFile=cloud-zap.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
DisableWelcomePage=no
WizardImageFile=wizard-cloud-zap.bmp
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
brazilianportuguese.FeaturesTitle=Conheça o Cloud Zap
brazilianportuguese.FeaturesSubtitle=Seu WhatsApp no computador, com recursos para o dia a dia.
brazilianportuguese.Feature1=Conversas e chamadas
brazilianportuguese.Feature1Detail=Mensagens, chamadas de voz e vídeo em uma interface nativa.
brazilianportuguese.Feature2=Mídias e Status
brazilianportuguese.Feature2Detail=Veja fotos, vídeos, documentos, links e publicações de Status.
brazilianportuguese.Feature3=Figurinhas
brazilianportuguese.Feature3Detail=Organize pacotes e importe figurinhas pelo Telegram ou Signal.
brazilianportuguese.Feature4=Ferramentas rápidas
brazilianportuguese.Feature4Detail=Acesse Zap Direto, PIX e StikSound com MyInstants.
brazilianportuguese.Feature5=Personalização
brazilianportuguese.Feature5Detail=Escolha temas e ajuste o visual do aplicativo.
brazilianportuguese.Credit=Feito por Heber Freitas - PriceDEV
english.FeaturesTitle=Discover Cloud Zap
english.FeaturesSubtitle=WhatsApp on your computer, with tools for everyday use.
english.Feature1=Chats and calls
english.Feature1Detail=Messages, voice and video calls in a native interface.
english.Feature2=Media and Status
english.Feature2Detail=View photos, videos, documents, links and Status updates.
english.Feature3=Stickers
english.Feature3Detail=Organize packs and import stickers from Telegram or Signal.
english.Feature4=Quick tools
english.Feature4Detail=Access Zap Direto, PIX and StikSound with MyInstants.
english.Feature5=Personalization
english.Feature5Detail=Choose themes and adjust the look of the app.
english.Credit=Feito por Heber Freitas - PriceDEV

[Tasks]
Name: "desktopicon"; Description: "Criar atalho na Área de Trabalho"; GroupDescription: "Atalhos adicionais:"
Name: "taskbaricon"; Description: "Fixar na Barra de Tarefas"; GroupDescription: "Atalhos adicionais:"

[Files]
Source: "..\..\target\release\cloud-zap.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\vendor\ctranslate2-4.8.4\ctranslate2.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\..\vendor\ctranslate2-4.8.4\libiomp5md.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\..\vendor\pdfium\pdfium.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{group}\Desinstalar {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; Tasks: desktopicon
Name: "{userappdata}\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; Tasks: taskbaricon

[Run]
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -Command ""try {{ $s = New-Object -ComObject Shell.Application; $f = $s.Namespace('{app}'); $i = $f.ParseName('{#MyAppExeName}'); $v = $i.Verbs() | Where-Object {{ $_.Name -match 'taskbar|barra de tarefas' }} | Select-Object -First 1; if ($v) {{ $v.DoIt() }} }} catch {{}}"""; Flags: runhidden; Tasks: taskbaricon
Filename: "{app}\{#MyAppExeName}"; Description: "Iniciar {#MyAppName}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\{#MyAppExeName}"; Flags: nowait postinstall skipifnotsilent

[Code]
procedure AddFeature(Page: TWizardPage; TopPosition: Integer; Title, Detail: String);
var
  Heading, Description: TNewStaticText;
begin
  Heading := TNewStaticText.Create(Page);
  Heading.Parent := Page.Surface;
  Heading.Left := ScaleX(4);
  Heading.Top := ScaleY(TopPosition);
  Heading.Width := Page.SurfaceWidth - ScaleX(8);
  Heading.Font.Style := [fsBold];
  Heading.Caption := Title;

  Description := TNewStaticText.Create(Page);
  Description.Parent := Page.Surface;
  Description.Left := ScaleX(4);
  Description.Top := ScaleY(TopPosition + 17);
  Description.Width := Page.SurfaceWidth - ScaleX(8);
  Description.AutoSize := False;
  Description.WordWrap := True;
  Description.Height := ScaleY(27);
  Description.Caption := Detail;
end;

procedure InitializeWizard;
var
  Features: TWizardPage;
  Credit: TNewStaticText;
begin
  Features := CreateCustomPage(wpWelcome, CustomMessage('FeaturesTitle'), CustomMessage('FeaturesSubtitle'));
  AddFeature(Features, 0, CustomMessage('Feature1'), CustomMessage('Feature1Detail'));
  AddFeature(Features, 43, CustomMessage('Feature2'), CustomMessage('Feature2Detail'));
  AddFeature(Features, 86, CustomMessage('Feature3'), CustomMessage('Feature3Detail'));
  AddFeature(Features, 129, CustomMessage('Feature4'), CustomMessage('Feature4Detail'));
  AddFeature(Features, 172, CustomMessage('Feature5'), CustomMessage('Feature5Detail'));
  Credit := TNewStaticText.Create(Features);
  Credit.Parent := Features.Surface;
  Credit.Left := ScaleX(4);
  Credit.Top := ScaleY(222);
  Credit.Width := Features.SurfaceWidth - ScaleX(8);
  Credit.Font.Style := [fsItalic];
  Credit.Caption := CustomMessage('Credit');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  Exec('taskkill.exe', '/F /IM cloud-zap.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(400);
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    Exec('taskkill.exe', '/F /IM cloud-zap.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  end;

  if CurUninstallStep = usPostUninstall then
  begin
    if MsgBox(
      'Deseja apagar também todos os dados locais, sessão conectada, histórico e cache do Cloud Zap?' + #13#10 + #13#10 +
      'Se escolher "Sim", na próxima instalação o aplicativo abrirá limpo pedindo o QR Code novamente.',
      mbConfirmation, MB_YESNO
    ) = IDYES then
    begin
      DelTree(ExpandConstant('{localappdata}\cloudzap'), True, True, True);
      DelTree(ExpandConstant('{localappdata}\com.cloudzap.cloudzap'), True, True, True);
      DelTree(ExpandConstant('{userappdata}\cloudzap'), True, True, True);
      DelTree(ExpandConstant('{userappdata}\cloud-zap'), True, True, True);
      Exec(
        'powershell.exe',
        '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -Command "cmdkey /list | Select-String -Pattern ''cloud-zap|cloudzap'' | ForEach-Object { if ($_ -match ''Target:\s*(.+)$'') { cmdkey /delete:$($Matches[1].Trim()) } }"',
        '',
        SW_HIDE,
        ewWaitUntilTerminated,
        ResultCode
      );
    end;
  end;
end;
