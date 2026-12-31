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
    ("Aliases", ""), ("NameMapping", ""), ("KeywordTests", ""), ("TestedApps", "Add Clear CloseAll Count Delete Find Items RunAll TerminateAll"), ("Tables", ""), ("DBTables", ""), ("dotNET", ""), ("slPacker", "GetFileListFromFolder Pack PackCurrentTest"), ("Features", "Count Item"), ("Files", "Add CalculateHashValue Compare Contains ContainsFile Count CreateEmpty FileNameByIndex FileNameByName FileNamesList Items LastError NameByFileName NameByIndex NamesList Remove"), ("Regions", "Add AddPicture Compare Contains ContainsFile Count CreateRegionInfo FileNameByIndex FileNameByName FileNamesList Find FindRegion GetPicture Items LastError NameByFileName NameByIndex NamesList Remove"), ("Utils", "CreateStubObject Enumerator Picture Point Rect Size Timers"),
    ("XML", "Contains CreateCheckpointOptions CreateXML"),
    ("Log", "AppendFolder CallStackSettings Checkpoint CheckpointCount CreateFolder CreateIssueFromCurrentLog CreateNewAttributes CreatePictureConfiguration CustomMessage CustomMessageCount Enabled ErrCount Error Event EvnCount File FileCount FolderCheckpointCount FolderCount FolderErrCount FolderEvnCount \
        FolderFileAndLinkCount FolderImgCount FolderMsgCount FolderWrnCount ImgCount Link LinkCount LockEvents Message MsgCount Path Picture PopLogFolder PushLogFolder SaveResultsAs SaveToDisk UnlockEvents Warning WrnCount"),
    ("Project", "ConfigPath FileName Logs Name Path TestItems Variables"), ("ProjectSuite", "ConfigPath FileName Path TestItems Variables"),
    ("Sys", "Browser Child ChildCount Clipboard CPU CPUCount CPUUsage Desktop DomainName Exists Find FindAll FindAllChildren FindChild FindChildEx FindEx FindId FullName HighlightObject HostName Id Keys MemUsage Name OleObject OSInfo Process Refresh UserName WaitBrowser WaitChild WaitProcess WaitProperty WindowFromHandle"),
    ("aqHttp", "CreateGetRequest CreatePostRequest CreateRequest"), ("ADO", "CreateADOCommand CreateADOConnection CreateADODataSet CreateADOQuery CreateADOStoredProc CreateADOTable CreateCommand CreateConnection CreateRecordset"),
    ("DDT", "ADODriver CloseDriver CSVDriver CurrentDriver DriverByName ExcelDriver"), ("ImageRepository", ""), ("OCR", "Recognize"), ("PDF", "ConvertToText GetTextContent"), ("Runner", "CallMethod CallObjectMethodAsync Halt Pause SetObjectPropertyAsync Start Stop"), ("Options", "Run"), ("BuiltIn", ""), ("Utilities", ""), ("Storages", "Binary INI Registry XML"),
    ("WMI", "ComputerName ConnectToComputer CreateProcess GetEnvironmentVariable GetServiceState MaxEventCount PostDrivesInfo PostEnvironmentVariableInfo PostEventsInfo PostInstalledAppsInfo PostProcessorInfo ProcessExists Service WaitForComputer WaitForProcessExit WaitForServiceState"), ("HISUtils", "RegExpr StopWatch"), ("Win32API", ""), ("DLL", "DefineDLL DefineEnvironment DefineEnvironmentByDLL DefineType DefineTypeWithAlignment Load New Options"), ("WshShell", "AppActivate CreateShortcut CurrentDirectory Environment Exec ExpandEnvironmentStrings LogEvent Popup RegDelete RegRead RegWrite Run SendKeys SpecialFolders"), ("JavaClasses", ""),
];

/// The objects of TestComplete that are not here at all.
pub const ABSENT: [&str; 9] = ["AQtimeIntegration", "BDE", "DbgServices", "DebugAgent", "Jira", "ManualTestBuilder", "Mobile", "UserForms", "Web"];

/// Those of `Project.Variables` and `ProjectSuite.Variables`, besides the variables.
pub const VARIABLES: &str = "AddVariable GetVariableCategory GetVariableDefaultValue GetVariableDescription GetVariableName GetVariableType RemoveVariable VariableByName VariableCount VariableExists";

/// What TestComplete adds to each class of controls. Values are read with "get".
pub const CONTROLS: &[(&str, &str)] = &[
    ("TControl", "Exists VisibleOnScreen WaitProperty Click ClickR DblClick HoverMouse Drag"),
    ("TWinControl", "WndClass WndCaption Keys SetFocus"),
    ("TButtonControl", "ClickButton wState wChecked"),
    ("TCustomEdit", "wText SetText"),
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
    ChangeFileExt Copy Date DateTimeToStr DayOfWeek Dec Delay DirectoryExists EncodeDate ExceptionMessage ExtractFileDir ExtractFileDrive ExtractFileExt ExtractFileName ExtractFilePath FileExists FloatToStr Format FormatDateTime Frac GetEnvironmentVariable Inc Int IntToStr Length lesCurrentProject lesCurrentTestItem lesFull lsHTML lsJUnit lsMHT lsPackedHTML lsXML lsZip LowerCase MkSet Now pmHigher pmHighest pmLower pmLowest pmNormal Ord Pos QuotedStr \
    Random Randomize rfIgnoreCase rfReplaceAll Round SameText skAlt skCtrl skNoShift skShift spBottomMost spLargest spLeftMost spNearestToCenter spNone spRightMost spSmallest spTopMost Sqrt StringReplace StrToDate StrToDateTime StrToFloat StrToInt StrToIntDef toBottom toLeft toRight toTop Trim Trunc UpperCase VarToInt VarToStr";
