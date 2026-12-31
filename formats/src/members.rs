//! What the runner has of the objects of TestComplete, as its documentation writes it: the runner says with it what is missing, and the
//! editor what can be typed.

/// The helpers whose members are all known here.
pub const HELPERS: &[(&str, &str)] = &[
    ("aqString", "AddListItem ChangeListItem Compare Concat Contains DeleteListItem Find FindLast Format GetChar GetLength GetListItem GetListLength Insert ListSeparator Quote QuoteSymbol \
        Remove Replace StAll StLeading StrMatches StTrailing SubString ToLower ToUpper Trim Unquote"),
    ("aqConvert", "CurrencyToFormatStr CurrencyToStr DateTimeToFormatStr DateTimeToStr FloatToStr IntToStr StrToCurrency StrToDate StrToDateTime StrToFloat StrToInt StrToInt64 StrToTime \
        TimeIntervalToStr VarToBool VarToDateTime VarToFloat VarToInt VarToStr"),
    ("aqDateTime", "AddDays AddHours AddMinutes AddMonths AddSeconds AddTime Compare GetDay GetDayOfWeek GetDayOfYear GetHours GetMinutes GetMonth GetSeconds GetYear IsLeapYear Now \
        SetDateElements SetDateTimeElements SetTimeElements Time TimeInterval Today"),
    ("aqFile", "Compare Copy Create ctANSI ctUnicode ctUTF8 Delete Exists faRead faReadWrite faWrite GetCreationTime GetFileAttributes GetLastAccessTime GetLastWriteTime GetSize Move \
        OpenBinaryFile OpenTextFile ReadWholeTextFile Rename SetCreationTime SetFileAttributes SetLastAccessTime SetLastWriteTime WriteToTextFile"),
    ("aqFileSystem", "ChangeAttributes CheckAttributes CopyFile CopyFolder CreateFolder CreateTempFileName DeleteFile DeleteFolder Drives ExcludeTrailingBackSlash Exists ExpandFileName \
        ExpandUNCFileName faArchive faHidden faNormal faCompressed faDevice faDirectory faEncrypted faNotContentIndexed faOffline faReadOnly faReparsePoint faSparseFile faSystem faTemporary faVirtual fattrFree fattrInvert fattrSet FindFiles FindFolders GetCurrentFolder \
        GetDriveInfo GetFileDrive GetFileExtension GetFileFolder GetFileInfo GetFileName GetFileNameWithoutExtension GetFolderInfo GetRelativePath GetShortPathName \
        IncludeTrailingBackSlash MapNetworkDrive DisconnectNetworkDrive MoveFile MoveFolder RenameFile RenameFolder SetCurrentFolder"),
    ("aqObject", "CallMethod CheckProperty CompareProperty EmptyObject EmptyVariant GetFields GetMethods GetProperties GetPropertyValue GetVarType IsSupported GetEvents RaiseEvent SaveObjectSnapshotToFile SetPropertyValue varArray varBoolean varByRef varByte varCurrency varDate varDispatch varDouble varEmpty varError varInt64 varInteger varLongWord varNull varOleStr \
        varShortInt varSingle varSmallInt varUnknown varVariant varWord"),
    ("aqEnvironment", "GetEnvironmentVariable GetLocaleInfo GetWinAdditionalInfo IsPluginInstalled IsScriptExtensionInstalled LanguageForNonUnicodePrograms GetWinMajorVersion GetWinMinorVersion GetWinPlatform GetWinVersionBuild"),
    ("aqUtils", "Beep Delay GetCOMServerPath IsValidIdent SysErrorMessage Win32Check"),
    ("aqPerformance", "Check Start Value"),
    ("aqTestCase", "Begin CurrentTestCase End"),
    ("aqHttpStatusCode", "Accepted BadGateway BadRequest Conflict Continue Created ExpectationFailed Forbidden Found GatewayTimeout Gone HttpVersionNotSupported \
        InternalServerError LengthRequired MethodNotAllowed MovedPermanently MultipleChoices NoContent NonAuthoritativeInformation NotAcceptable NotFound \
        NotImplemented NotModified OK PartialContent PaymentRequired PreconditionFailed ProxyAuthenticationRequired RequestedRangeNotSatisfiable \
        RequestEntityTooLarge RequestTimeout RequestUriTooLong ResetContent SeeOther ServiceUnavailable SwitchingProtocols TemporaryRedirect Unauthorized \
        UnsupportedMediaType Unused UseProxy"),
    ("Indicator", "Clear Hide PopText PushText Show Text"),
];

/// The other objects, with what is used of them. Those without anything have the names of something of the project, or are not known.
pub const OBJECTS: &[(&str, &str)] = &[
    ("Aliases", ""), ("NameMapping", ""), ("KeywordTests", ""), ("TestedApps", "Add Clear CloseAll Count Delete Find Items RunAll TerminateAll"), ("Tables", ""), ("DBTables", ""), ("dotNET", ""), ("slPacker", "GetFileListFromFolder Pack PackCurrentTest"), ("Features", "Count Item"), ("Files", "Add CalculateHashValue Compare Contains ContainsFile Count CreateEmpty FileNameByIndex FileNameByName FileNamesList Items LastError NameByFileName NameByIndex NamesList Remove"), ("Objects", "Add Compare Contains ContainsFile Count FileNameByIndex FileNameByName FileNamesList Items LastError NameByFileName NameByIndex NamesList Remove Save StoredObject Update"), ("Regions", "Add AddPicture Compare Contains ContainsFile Count CreateRegionInfo FileNameByIndex FileNameByName FileNamesList Find FindRegion GetPicture Items LastError NameByFileName NameByIndex NamesList Remove"), ("Utils", "CreateStubObject Enumerator Picture Point Rect Size Timers"),
    ("XML", "Contains CreateCheckpointOptions CreateXML"),
    ("Log", "AppendFolder CallStackSettings Checkpoint CheckpointCount CreateFolder CreateIssueFromCurrentLog CreateNewAttributes CreatePictureConfiguration CustomMessage CustomMessageCount Enabled ErrCount Error Event EvnCount File FileCount FolderCheckpointCount FolderCount FolderErrCount FolderEvnCount \
        FolderFileAndLinkCount FolderImgCount FolderMsgCount FolderWrnCount ImgCount Link LinkCount LockEvents Message MsgCount Path Picture PopLogFolder PushLogFolder SaveResultsAs SaveToDisk SetDefaultPictureConfiguration UnlockEvents Warning WrnCount"),
    ("Project", "ConfigPath FileName Logs Name Path TestItems Variables"), ("ProjectSuite", "ConfigPath FileName Path TestItems Variables"),
    ("Sys", "Browser Child ChildCount Clipboard CPU CPUCount CPUUsage Desktop DomainName Exists Find FindAll FindAllChildren FindChild FindChildEx FindEx FindId FullName HighlightObject HostName Id Keys MemUsage Name OleObject OSInfo Process Refresh UserName WaitBrowser WaitChild WaitProcess WaitProperty WindowFromHandle"),
    ("aqHttp", "CreateGetRequest CreatePostRequest CreateRequest"), ("ADO", "CreateADOCommand CreateADOConnection CreateADODataSet CreateADOQuery CreateADOStoredProc CreateADOTable CreateCommand CreateConnection CreateRecordset"),
    ("DDT", "ADODriver CloseDriver CSVDriver CurrentDriver DriverByName ExcelDriver"), ("ImageRepository", ""), ("OCR", "Recognize"), ("PDF", "ConvertToText GetTextContent"), ("Runner", "CallMethod CallObjectMethodAsync Halt Pause SetObjectPropertyAsync Start Stop"), ("Options", "Run"), ("BuiltIn", ""), ("Utilities", ""), ("Storages", "Binary INI Registry XML"),
    ("WMI", "ComputerName ConnectToComputer CreateProcess GetEnvironmentVariable GetServiceState MaxEventCount PostDrivesInfo PostEnvironmentVariableInfo PostEventsInfo PostInstalledAppsInfo PostProcessorInfo ProcessExists Service WaitForComputer WaitForProcessExit WaitForServiceState"), ("HISUtils", "RegExpr StopWatch"), ("Win32API", ""), ("DLL", "Callback DefineDLL DefineEnvironment DefineEnvironmentByDLL DefineType DefineTypeWithAlignment Load New Options"), ("WshShell", "AppActivate CreateShortcut CurrentDirectory Environment Exec ExpandEnvironmentStrings LogEvent Popup RegDelete RegRead RegWrite Run SendKeys SpecialFolders"), ("JavaClasses", ""),
];

/// What the objects of a script give besides texts and numbers: `Process>Process`, a member and the name in `MADE` of what comes out of it. As it is known without running anything, only
/// what is always the same: not what `Sys.OleObject` or a variable of the project have.
pub const GIVES: &[(&str, &str)] = &[
    ("Sys", "Child>Any Desktop>Desktop Find>Any FindChild>Any FindChildEx>Any FindEx>Any FindId>Any OSInfo>OSInfo Process>Process WaitChild>Any WaitProcess>Process WindowFromHandle>Control"),
    ("aqFile", "OpenBinaryFile>BinaryFile OpenTextFile>TextFile"),
    ("aqFileSystem", "Drives>Drives FindFiles>FileItems FindFolders>FolderItems GetDriveInfo>Drive GetFileInfo>File GetFolderInfo>Folder"),
    ("aqObject", "GetFields>Fields GetMethods>Methods GetProperties>Properties"),
    ("aqHttp", "CreateGetRequest>HttpRequest CreatePostRequest>HttpRequest CreateRequest>HttpRequest"),
    ("ADO", "CreateADOCommand>ADOCommand CreateADOConnection>ADOConnection CreateADODataSet>ADODataSet CreateADOQuery>ADOQuery CreateADOStoredProc>ADOStoredProc CreateADOTable>ADOTable \
        CreateCommand>Command CreateConnection>Connection CreateRecordset>Recordset"),
    ("DDT", "ADODriver>Driver CSVDriver>Driver CurrentDriver>Driver DriverByName>Driver ExcelDriver>Driver"),
    ("DLL", "DefineDLL>Definition Options>DLLOptions"), ("Features", "Item>Feature"), ("HISUtils", "RegExpr>RegExpr StopWatch>StopWatch"),
    ("Log", "CallStackSettings>CallStackSettings CreateNewAttributes>LogAttributes CreatePictureConfiguration>PictureConfiguration"), ("OCR", "Recognize>OCRText"), ("Options", "Run>RunOptions"),
    ("Project", "Logs>Logs TestItems>TestItems Variables>Variables"), ("ProjectSuite", "TestItems>SuiteItems Variables>Variables"),
    ("Objects", "Items>StoredObject StoredObject>StoredObject"), ("Regions", "Find>Rect FindRegion>Rect GetPicture>Picture"), ("Runner", "CallObjectMethodAsync>AsyncResult SetObjectPropertyAsync>AsyncResult"),
    ("Storages", "Binary>Section INI>Section Registry>Section XML>Section"), ("TestedApps", "Items>TestedApp"),
    ("Utils", "Enumerator>Enumerator Picture>Picture Point>Point Rect>Rect Size>Size Timers>Timers"), ("WMI", "Service>WMIService"),
    ("WshShell", "CreateShortcut>Shortcut Environment>Environment Exec>Exec SpecialFolders>SpecialFolders"), ("XML", "CreateCheckpointOptions>XmlCheckpointOptions"),
];

/// The objects that others give, with what they have, written as in `GIVES`. `<Dataset` is all that another one has. The controls are apart: see `Control` in `given`.
pub const MADE: &[(&str, &str)] = &[
    ("Any", "<Process <Control"),
    ("Process", "AWTObject>Control Child>Control ChildCount Close CommandLine CPUUsage Exists FileVersionInfo Find>Control FindAll FindAllChildren FindChild>Control FindChildEx>Control FindEx>Control FindId>Control FullName HandleCount Id Index IsOpen JavaFXObject>Control \
        MappedName MemUsage Name Parent Path Priority ProcessName ProcessType Refresh SaveDumpToFile SaveDumpToLog SessionId SwingObject>Control SWTObject>Control System Terminate ThreadCount UIAObject>Control UserName Validate VCLObject>Control VMSize WaitAWTObject>Control WaitChild>Control \
        WaitJavaFXObject>Control WaitProperty WaitSwingObject>Control WaitSWTObject>Control WaitUIAObject>Control WaitVCLObject>Control WaitWindow>Control WaitWinFormsObject>Control WaitWPFObject>Control Window>Control WinFormsObject>Control WPFObject>Control"),
    // What any of them has besides `CONTROLS` and `OF_CONTROLS`.
    ("Control", "AWTObject>Control Child>Control ChildCount Find>Control FindAll FindAllChildren FindChild>Control FindChildEx>Control FindEx>Control FullName Handle JavaFXObject>Control MappedName Parent>Control Picture>Picture Refresh \
        SwingObject>Control SWTObject>Control UIAObject>Control VCLObject>Control WaitChild>Control WaitWindow>Control Window>Control WinFormsObject>Control WPFObject>Control"),
    // One of `Objects`, and what it has: `Check` is only of the outer one.
    ("StoredObject", "Check ChildByName>KeptObject ChildCount Children>KeptObject Name Properties>KeptProperty PropertyByName>KeptProperty PropertyCount"),
    ("KeptObject", "ChildByName>KeptObject ChildCount Children>KeptObject Name Properties>KeptProperty PropertyByName>KeptProperty PropertyCount"),
    ("KeptProperty", "Name Value"),
    ("Desktop", "ActiveWindow>Control FocusedWindow>Control Height KeyDown Keys KeyUp MouseDown MouseUp MouseX MouseY ObjectFromPoint>Control Picture>Picture PictureUnderMouse>Picture Width WindowFromHandle>Control"),
    ("OSInfo", "Edition FullName MediaCenter Name NetCoreCount NetCoreVersion RemoteSession ServicePackVersion SystemDirectory TabletPC TempDirectory Version VirtualPC VMWare Windows64bit WindowsDirectory"),
    ("Picture", "Compare CreatePictureConfiguration>PictureConfiguration Difference>Picture Find>Rect GetRect>Picture LoadFromFile Pixels SaveToClipboard SaveToFile Size>Size Stretch"),
    ("PictureConfiguration", "ColorDepth CompressionLevel GrayScale Interlaced Quality"), ("Point", "X Y"), ("Rect", "Bottom Left Right Top"), ("Size", "Height Width"),
    ("TextFile", "Close Column Cursor FileLength IsEndOfFile IsEndOfLine Line LineLength LinesCount ReadAll ReadLine ReadString ReadToSymbol SetPosition Skip SkipLine SkipSpaces Write WriteBlankLines WriteLine"),
    ("BinaryFile", "Close Cursor IsEndOfFile ReadBool ReadByte ReadBytes ReadCurrency ReadDate ReadFloat ReadInt ReadInt64 ReadShort ReadString WriteBool WriteByte WriteBytes WriteCurrency WriteDate WriteFloat WriteInt WriteInt64 WriteShort WriteString"),
    ("Entry", "Attributes Copy DateCreated DateLastAccessed DateLastModified Delete Drive>Drive Exists Move Name ParentFolder>Folder Path SetAttributes ShortName ShortPath Size"),
    ("File", "<Entry CertificateInfo>CertificateInfo Compare NameWithoutExtension OpenBinaryFile>BinaryFile OpenTextFile>TextFile ReadWholeTextFile VersionInfo>VersionInfo WriteToTextFile"),
    ("Folder", "<Entry Files>FileItems IsRootFolder SubFolders>FolderItems"),
    ("Drive", "DriveLetter DriveType Files>FileItems FileSystem Folders>FolderItems FreeSpace SerialNumber TotalSize"),
    ("FileItems", "Count HasNext Item>File Next>File Reset Skip"), ("FolderItems", "Count HasNext Item>Folder Next>Folder Reset Skip"), ("Drives", "Count HasNext Item>Drive Next>Drive Reset Skip"),
    ("VersionInfo", "FileBuildVersion FileFlags FileMajorVersion FileMinorVersion FileRevisionVersion FileSubType FileType Languages OSFile ProductBuildVersion ProductMajorVersion ProductMinorVersion ProductRevisionVersion"),
    ("CertificateInfo", "Algorithm Issuer NotAfter NotBefore PublicKey SerialNumber Subject Version"),
    ("Fields", "Count HasNext Item>Field Next>Field Reset Skip"), ("Methods", "Count HasNext Item>Method Next>Method Reset Skip"), ("Properties", "Count HasNext Item>Property Next>Property Reset Skip"),
    ("Field", "Category Name Value"), ("Method", "HasRetValue Name ParamCount ParamName ParamType ValueType"), ("Property", "Access Name ParamCount ParamName ParamType Value ValueType"),
    ("HttpRequest", "Send>HttpResponse SetHeader SetTimeouts"), ("HttpResponse", "AllHeaders GetHeader SaveToFile StatusCode StatusText Text"),
    ("Dataset", "Active Append Bof Bookmark Cancel CancelBatch CancelUpdates CanModify CheckBrowseMode Close ConnectionString ControlsDisabled Delete DisableControls Edit EnableControls Eof Field>DatasetField FieldByName>DatasetField FieldCount \
        FieldValues Filter Filtered FindField>DatasetField First GetBookmark GotoBookmark Insert IsEmpty Last LoadFromFile Locate LockType Modified MoveBy Next Open Parameters>Parameters Post Prior RecNo RecordCount Recordset>Recordset \
        RecordsetState Refresh Requery SaveToFile Sort State Supports UpdateBatch"),
    ("ADOQuery", "<Dataset ExecSQL SQL"), ("ADOCommand", "<Dataset CommandText Execute"), ("ADODataSet", "<Dataset CommandText"), ("ADOTable", "<Dataset TableName"), ("ADOStoredProc", "<Dataset ExecProc ProcedureName"),
    ("DatasetField", "AsBoolean AsCurrency AsDateTime AsFloat AsInteger AsString AsVariant CanModify Clear CurValue DataSize DataType DisplayLabel DisplayName DisplayText FieldName FieldNo FullName Index IsBlob IsNull NewValue OldValue ReadOnly Size Text Value"),
    ("Parameters", "ParamByName>Parameter"), ("Parameter", "Value"),
    ("ADOConnection", "Attributes Close CommandTimeout Connected ConnectionString ConnectionTimeout CursorLocation DefaultDatabase Errors>Errors Execute>Recordset InTransaction IsolationLevel KeepConnection LoginPrompt Mode Open Properties Provider State Version"),
    // Those of Windows, ADODB.
    ("Connection", "Attributes BeginTrans Cancel Close CommandTimeout CommitTrans ConnectionString ConnectionTimeout CursorLocation DefaultDatabase Errors>Errors Execute>Recordset IsolationLevel Mode Open OpenSchema>Recordset Properties Provider RollbackTrans State Version"),
    ("Command", "ActiveConnection>Connection Cancel CommandText CommandTimeout CommandType CreateParameter>CommandParameter Execute>Recordset Name NamedParameters Parameters>CommandParameters Prepared Properties State"),
    ("CommandParameters", "Append Count Delete Item>CommandParameter Refresh"), ("CommandParameter", "AppendChunk Attributes Direction Name NumericScale Precision Properties Size Type Value"),
    ("Recordset", "AbsolutePage AbsolutePosition ActiveCommand>Command ActiveConnection>Connection AddNew BOF Bookmark CacheSize Cancel CancelBatch CancelUpdate Clone>Recordset Close CompareBookmarks CursorLocation CursorType DataMember DataSource Delete EditMode EOF \
        Fields>RecordsetFields Filter Find GetRows GetString Index LockType MarshalOptions MaxRecords Move MoveFirst MoveLast MoveNext MovePrevious NextRecordset>Recordset Open PageCount PageSize Properties RecordCount Requery Resync Save Seek Sort Source State Status StayInSync Supports Update UpdateBatch"),
    ("RecordsetFields", "Append CancelUpdate Count Delete Item>RecordsetField Refresh Resync Update"), ("RecordsetField", "ActualSize AppendChunk Attributes DefinedSize GetChunk Name NumericScale OriginalValue Precision Properties Status Type UnderlyingValue Value"),
    ("Errors", "Clear Count Item>Error Refresh"), ("Error", "Description HelpContext HelpFile NativeError Number Source SQLState"),
    ("Driver", "ColumnCount ColumnName DriveMethod EOF BOF First Name Next Value"), ("Definition", "DefineAlias DefineProc DLLNickname"), ("DLLOptions", "ClearSettingsBeforeEachRun StringParameterMaxLength"),
    ("Feature", "Description Name Run Scenarios>Scenarios StopOnError Tags>Tags"), ("Scenarios", "Count Item>Scenario"), ("Scenario", "Description Examples>Examples Name Run StopOnError Tags>Tags"), ("Tags", "Contains Count Item"),
    ("Examples", "Count Item>Example"), ("Example", "Run Tags>Tags"),
    ("RegExpr", "Compile CompilerErrorPos ErrorMsg Exec ExecNext ExecPos Expression InputString LastError LinePairedSeparator LineSeparators Match MatchLen MatchPos ModifierStr Replace SpaceChars SubExprMatchCount Substitute WordChars"),
    ("StopWatch", "Reset Split Start Stop ToString"),
    ("CallStackSettings", "EnableStackOnCheckpoint EnableStackOnError EnableStackOnEvent EnableStackOnFile EnableStackOnImage EnableStackOnLink EnableStackOnMessage EnableStackOnWarning"),
    ("LogAttributes", "BackColor Bold ExtendedMessageAsPlainText FontColor Italic StrikeOut Underline"),
    ("OCRText", "Block>OCRBlock BlockByText>OCRBlock BlockCount CheckText FullText"), ("OCRBlock", "Bounds>Bounds Click ClickM ClickNextTo ClickR DblClick DblClickR Drag Exists HoverMouse SendKeys Text"), ("Bounds", "Bottom Height Left Right Top Width"),
    ("RunOptions", "CaseSensitive ClickOnButton Delay ErrorDialog IgnoreOverWindow ObjectSearchStrategy PressEnter PressEsc SendWMClose StopOnUnexpWindow Timeout"),
    ("TestItems", "Current>TestItem ItemCount TestItem>TestItem"), ("TestItem", "Count Description ElementToBeRun>TestElement Enabled ItemCount Iteration Name Parent>TestItem StopOnError StopOnException TestItem>TestItem Timeout"),
    ("TestElement", "Caption ParamCount ParamName ParamType ParamValue"), ("SuiteItems", "Current>SuiteItem ItemCount TestItem>SuiteItem"), ("SuiteItem", "Description Enabled ProjectLocation ProjectName StopOnError Timeout"), ("Logs", "LogItem LogItemsCount"),
    ("AsyncResult", "Completed ReturnValue WaitForCompletion"),
    ("Section", "Clear DeleteSubSection DeleteSubSectionByIndex GetOption GetOptionByIndex GetOptionName GetOptionNames GetSectionName GetSectionNames GetSubSection>Section GetSubSectionByIndex>Section Name OptionCount OptionExists RemoveOption \
        RemoveOptionByIndex Save SaveAs SectionCount SetOption SetOptionByIndex SubSectionExists"),
    ("TestedApp", "Activate ActiveParams>TestedApp AutoRunOnRecording Close CommandLineParameters Count FileName FullFileName IsActive ItemName Launch Name Params>TestedApp Path Run>Process SimpleParams>TestedApp Terminate WorkFolder"),
    ("Enumerator", "AtEnd Item MoveFirst MoveNext"), ("Timers", "Add>Timer Clear Count Delete Items>Timer"), ("Timer", "Enabled Interval Name TimerProc"),
    ("XmlCheckpointOptions", "CompareInSubTreeMode ExtendedLogging IgnoreAttributes IgnoreNamespaceDeclarations IgnoreNodeOrder IgnorePrefixes"),
    // Those of Windows, of WScript.Shell and of WMI.
    ("Shortcut", "Arguments Description FullName Hotkey IconLocation RelativePath Save TargetPath WindowStyle WorkingDirectory"), ("Environment", "Count Item Length Remove"), ("SpecialFolders", "Count Item Length"),
    ("Exec", "ExitCode ProcessID Status StdErr>Stream StdIn>Stream StdOut>Stream Terminate"), ("Stream", "AtEndOfLine AtEndOfStream Close Column Line Read ReadAll ReadLine Skip SkipLine Write WriteBlankLines WriteLine"),
    ("WMIService", "Delete ExecMethod ExecNotificationQuery ExecQuery>WMIObjects Get InstancesOf>WMIObjects"), ("WMIObjects", "Count Item ItemIndex"),
];

/// What an object has, by its name in `HELPERS`, `OBJECTS` or `MADE`: each member and, when it is known, what it gives.
pub fn all_of(object: &str) -> Vec<(&'static str, Option<&'static str>)> {
    let mut out = Vec::new();
    for (_, names) in HELPERS.iter().chain(OBJECTS).chain(GIVES).chain(MADE).filter(|o| o.0.eq_ignore_ascii_case(object)) {
        for n in names.split_whitespace() {
            match (n.strip_prefix('<'), n.split_once('>')) {
                (Some(other), _) => out.extend(all_of(other)),
                (_, Some((name, gives))) => out.push((name, Some(gives))),
                _ => out.push((n, None)),
            }
        }
    }
    if object == "Control" {
        out.extend(CONTROLS.iter().map(|c| c.1).chain(CLASSES.iter().map(|c| c.2)).chain([OF_CONTROLS]).flat_map(str::split_whitespace).map(|n| (n, None)));
    }
    out
}

/// What a member of an object gives, by its name in `MADE`.
pub fn given(object: &str, member: &str) -> Option<&'static str> {
    all_of(object).into_iter().find_map(|(n, gives)| gives.filter(|_| n.eq_ignore_ascii_case(member)))
}

/// What `Win32API` has: constants, functions and structures. How it is written is in its first line.
pub const WIN32: &str = include_str!("win32.txt");

/// The names of `Win32API`, once each one.
pub fn of_windows() -> impl Iterator<Item = &'static str> {
    WIN32.lines().skip(1).filter(|l| *l != "--").map(|l| l.split(['=', ' ']).next().unwrap_or(l))
}

/// The fields of a structure of `Win32API`, by any of its names.
pub fn fields_of(structure: &str) -> Vec<&'static str> {
    let line = WIN32.lines().skip_while(|l| *l != "--").skip(1).skip_while(|l| *l != "--").skip(1).find(|l| {
        let mut parts = l.splitn(3, ' ');
        parts.next().is_some_and(|n| n.eq_ignore_ascii_case(structure)) || parts.next().is_some_and(|others| others.split('|').any(|n| n.eq_ignore_ascii_case(structure)))
    });
    line.map_or(vec![], |l| l.split(' ').skip(4).filter_map(|f| f.split_once(':')).map(|f| f.0).collect())
}

/// What is known to be missing of objects that are here: only this is said of them, because the rest may be a name of the project.
pub const LACKING: [(&str, &str); 1] = [("Objects", "Load")];

/// The objects of TestComplete that are not here at all.
pub const ABSENT: [&str; 9] = ["AQtimeIntegration", "BDE", "DbgServices", "DebugAgent", "Jira", "ManualTestBuilder", "Mobile", "UserForms", "Web"];

/// Those of `Project.Variables` and `ProjectSuite.Variables`, besides the variables.
pub const VARIABLES: &str = "AddVariable GetVariableCategory GetVariableDefaultValue GetVariableDescription GetVariableName GetVariableType RemoveVariable VariableByName VariableCount VariableExists";

/// What TestComplete adds to each class of controls. Values are read with "get".
pub const CONTROLS: &[(&str, &str)] = &[
    ("TControl", "Exists VisibleOnScreen WaitProperty Click ClickR DblClick HoverMouse Drag"),
    ("TWinControl", "WndClass WndCaption Keys SetFocus"),
    ("TButtonControl", "ClickButton wState wChecked"),
    ("TCustomEdit", "wText wSelection SetText"),
    ("TCustomCombo", "wText SetText ClickItem wItemCount wItemList wItem wSelectedItem"),
    ("TCustomListBox", "ClickItem ClickItemXY SelectItem wItemCount wItemList wItem wSelectedItem"),
    ("TCustomGrid", "wRowCount wColumnCount wValue ClickCell DblClickCell ClickColumnHeader"),
    ("TCustomTabControl", "ClickTab"),
    ("TCustomForm", "Close Activate"),
];

/// The classes of `CONTROLS` that go with a class of a program, by a part of its name, and what Delphi has in them. The first line that fits. A program may have
/// classes of its own: when none fits, nothing is known.
pub const CLASSES: &[(&[&str], &[&str], &str)] = &[
    (&["speedbutton", "label", "shape", "image", "gradient", "bevel", "shader"], &[], "Caption"),
    (&["menuitem"], &[], "Caption Checked Click"),
    (&["checklistbox", "listbox"], &["TWinControl", "TCustomListBox"], "Checked Count ItemIndex Items Selected"),
    (&["radiogroup"], &["TWinControl"], "ItemIndex Items"),
    (&["checkbox", "radiobutton"], &["TWinControl", "TButtonControl"], "Caption Checked State"),
    (&["button", "btn"], &["TWinControl", "TButtonControl"], "Caption Down"),
    (&["combo"], &["TWinControl", "TCustomCombo"], "DroppedDown ItemIndex Items ReadOnly Text"),
    (&["dateedit", "datetimepicker"], &["TWinControl", "TCustomEdit"], "Date ReadOnly Text"),
    (&["edit", "memo"], &["TWinControl", "TCustomEdit"], "Lines MaxLength Modified ReadOnly Text"),
    (&["grid"], &["TWinControl", "TCustomGrid"], "Cells Col ColCount FixedCols FixedRows Row RowCount"),
    (&["pagecontrol", "tabcontrol"], &["TWinControl", "TCustomTabControl"], "ActivePage ActivePageIndex PageCount"),
    (&["tabsheet", "panel", "groupbox", "scrollbox"], &["TWinControl"], "Caption TabVisible"),
    (&["form"], &["TWinControl", "TCustomForm"], "ActiveControl Caption ModalResult"),
];

/// What is known of the controls of a class, from the most to the least its own. Nothing when it is not known.
pub fn of_class(class: &str) -> Option<Vec<&'static str>> {
    let low = class.to_lowercase();
    let (_, classes, own) = CLASSES.iter().find(|c| c.0.iter().any(|p| low.contains(p)))?;
    let of = |name: &str| CONTROLS.iter().find(|c| c.0 == name).map(|c| c.1);
    Some(std::iter::once(*own).chain(classes.iter().rev().filter_map(|c| of(c))).chain(of("TControl")).collect())
}

/// Of any control, besides `CONTROLS`.
pub const OF_CONTROLS: &str = "BringToFront Clear Enabled Find FindChild Height Left MouseWheel Name RemoveFocus SetChecked Top Visible Width";

/// Functions and constants that are written alone.
pub const FUNCTIONS: &str = "Abs AnsiLowerCase AnsiUpperCase cbChecked cbGrayed cbUnchecked clAqua clBlack clBlue clDkGray clFuchsia clGray clGreen clLime clLtGray clMaroon clNavy clOlive clPurple clRed clSilver clTeal clWhite clYellow \
    cmpContains cmpEndsWith cmpEqual cmpGreater cmpGreaterOrEqual cmpIn cmpLess cmpLessOrEqual cmpMatches cmpNotContains cmpNotEndsWith cmpNotEqual cmpNotIn cmpNotMatches cmpNotStartsWith cmpStartsWith \
    ChangeFileExt Copy CreateVariantArray CreateVariantArray2 CreateVariantArray3 Date DateTimeToStr DayOfWeek Dec Delay DirectoryExists EncodeDate ExceptionMessage ExtractFileDir ExtractFileDrive ExtractFileExt ExtractFileName ExtractFilePath FileExists FloatToStr Format FormatDateTime Frac GetEnvironmentVariable Inc Int IntToStr Length lesCurrentProject lesCurrentTestItem lesFull lsHTML lsJUnit lsMHT lsPackedHTML lsXML lsZip LowerCase MkSet Now pmHigher pmHighest pmLower pmLowest pmNormal Ord Pos QuotedStr \
    Random Randomize rfIgnoreCase rfReplaceAll Round SameText skAlt skCtrl skNoShift skShift spBottomMost spLargest spLeftMost spNearestToCenter spNone spRightMost spSmallest spTopMost Sqrt StringReplace StrToDate StrToDateTime StrToFloat StrToInt StrToIntDef toBottom toLeft toRight toTop Trim Trunc UpperCase VarToInt VarToStr";
