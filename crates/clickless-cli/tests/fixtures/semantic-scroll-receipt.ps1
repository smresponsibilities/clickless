# Only numeric snapshots from the isolated synthetic WPF provider.
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Text;

public static class SemanticScrollReceipt {
    static readonly Encoding StrictUtf8 = new UTF8Encoding(false, true);

    public static void Publish(string path, string value) {
        string staging = path + ".tmp";
        File.WriteAllText(staging, value, StrictUtf8);
        // Single writer and same directory. Do not delete the destination
        // before moving, and permit readers of the previous snapshot.
        if (File.Exists(path)) File.Replace(staging, path, null);
        else File.Move(staging, path);
    }

    public static FileStream OpenSnapshot(string path) {
        return new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
    }

    public static string Read(string path) {
        try {
            using (var stream = OpenSnapshot(path)) {
                if (stream.Length == 0 || stream.Length > 512) throw new InvalidDataException("Invalid WPF receipt length");
                using (var reader = new StreamReader(stream, StrictUtf8))
                    return reader.ReadToEnd();
            }
        } catch (FileNotFoundException) { return null; }
        catch (IOException error) {
            uint code = unchecked((uint)error.HResult);
            // Missing first publication and real Windows sharing/locking
            // races are unsampled. Access denied and other I/O errors fail.
            if (code == 0x80070020u || code == 0x80070021u) return null;
            throw;
        }
    }
}
'@

function Test-SemanticScrollReceipt {
    $directory = Join-Path ([IO.Path]::GetTempPath()) ('clickless-scroll-receipt-' + [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($directory) | Out-Null
    try {
        $path = Join-Path $directory 'scroll-oracle'
        if ($null -ne [SemanticScrollReceipt]::Read($path)) { throw 'Missing receipt was sampled' }
        [SemanticScrollReceipt]::Publish($path, '16 0 0 150')
        $older = [SemanticScrollReceipt]::OpenSnapshot($path)
        try {
            [SemanticScrollReceipt]::Publish($path, '91 0 0 150')
            if ([SemanticScrollReceipt]::Read($path) -cne '91 0 0 150') { throw 'New snapshot was not published' }
            $reader = New-Object IO.StreamReader($older)
            try {
                if ($reader.ReadToEnd() -cne '16 0 0 150') { throw 'Concurrent reader no longer owns its complete older snapshot' }
            } finally { $reader.Dispose() }
        } finally { $older.Dispose() }
        if ($env:OS -eq 'Windows_NT') {
            $held = [IO.File]::Open($path, [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
            try {
                if ($null -ne [SemanticScrollReceipt]::Read($path)) { throw 'Sharing violation was sampled' }
            } finally { $held.Dispose() }
        }
        $denied = $false
        try { [void][SemanticScrollReceipt]::Read($directory) } catch [UnauthorizedAccessException] { $denied = $true }
        if (-not $denied) { throw 'Access-denied error was swallowed' }
        [IO.File]::WriteAllText($path, '')
        $rejected = $false
        try { [void][SemanticScrollReceipt]::Read($path) } catch [IO.InvalidDataException] { $rejected = $true }
        if (-not $rejected) { throw 'Empty receipt was sampled' }
    } finally { [IO.Directory]::Delete($directory, $true) }
    Write-Output 'WPF snapshot preflight passed (atomic replacement with open reader, absent/empty and access-denied controls)'
}
