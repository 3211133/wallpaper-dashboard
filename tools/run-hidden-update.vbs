Option Explicit

Dim shell, args, command, exitCode
Set shell = CreateObject("WScript.Shell")
Set args = WScript.Arguments

If args.Count < 4 Then
    WScript.Quit 87
End If

On Error Resume Next
shell.CurrentDirectory = args.Item(1)
If Err.Number <> 0 Then
    WScript.Quit 3
End If
On Error GoTo 0

command = QuoteArgument(args.Item(0)) _
    & " update --config " & QuoteArgument(args.Item(2)) _
    & " --output " & QuoteArgument(args.Item(3))

If args.Count > 4 Then
    command = command & " --data " & QuoteArgument(args.Item(4))
End If

exitCode = shell.Run(command, 0, True)
WScript.Quit exitCode

Function QuoteArgument(value)
    QuoteArgument = Chr(34) & value & Chr(34)
End Function
