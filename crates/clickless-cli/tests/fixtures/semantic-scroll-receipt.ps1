# Only numeric snapshots from the isolated synthetic WPF provider.
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Text;

// Single dispatcher thread owns each publisher. Suppress identical
// publications without changing how a reader sees a changed snapshot.
public sealed class SemanticScrollPublisher {
    private readonly string path;
    private string previous;
    public SemanticScrollPublisher(string path) { this.path = path; }
    public bool PublishChanged(string value) {
        if (String.IsNullOrEmpty(value)) throw new InvalidDataException("Invalid WPF publication");
        if (String.Equals(previous, value, StringComparison.Ordinal)) return false;
        SemanticScrollReceipt.Publish(path, value);
        previous = value; // Never suppress a retry after an I/O failure.
        return true;
    }
}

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

# A judgment about half-pages uses one complete independent WPF snapshot.
# Values are geometry [0..3], inner/outer/sibling DIP offsets [4..6], and viewport [7].
function Assert-SemanticHalfPage([int[]]$from, [int[]]$to, [int]$direction) {
    if ($from.Count -ne 8 -or $to.Count -ne 8 -or $direction -cnotin @(-1, 1)) {
        throw 'Incomplete half-page measurement'
    }
    $delta = [long]$to[4] - [long]$from[4]
    if ($from[7] -le 0 -or $to[7] -ne $from[7] -or
        $to[5] -ne $from[5] -or $to[6] -ne $from[6] -or
        $direction * $delta -le 0 -or [Math]::Abs(2 * $direction * $delta - $from[7]) -gt 3) {
        throw ("Explicit half-page mismatch: direction={0}, before=[{1}], observed=[{2}]" -f
            $direction, ($from -join ','), ($to -join ','))
    }
}

function Test-SemanticScrollReceipt {
    $directory = Join-Path ([IO.Path]::GetTempPath()) ('clickless-scroll-receipt-' + [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($directory) | Out-Null
    try {
        $path = Join-Path $directory 'scroll-oracle'
        if ($null -ne [SemanticScrollReceipt]::Read($path)) { throw 'Missing receipt was sampled' }
        $publisher = New-Object SemanticScrollPublisher($path)
        $invalid = $false
        try { [void]$publisher.PublishChanged('') } catch [IO.InvalidDataException] { $invalid = $true }
        if (-not $invalid) { throw 'Empty snapshot publication was silently suppressed' }
        $missingDir = Join-Path $directory 'not-yet'
        $retry = New-Object SemanticScrollPublisher((Join-Path $missingDir 'oracle'))
        $failed = $false
        try { [void]$retry.PublishChanged('0 0 0') } catch [IO.DirectoryNotFoundException] { $failed = $true }
        if (-not $failed) { throw 'Unpublished snapshot unexpectedly succeeded' }
        [IO.Directory]::CreateDirectory($missingDir) | Out-Null
        if (-not $retry.PublishChanged('0 0 0')) { throw 'Failed write incorrectly became the previous snapshot' }
        if (-not $publisher.PublishChanged('16 0 0 150') -or $publisher.PublishChanged('16 0 0 150')) {
            throw 'The dispatcher must publish a first snapshot once'
        }
        $older = [SemanticScrollReceipt]::OpenSnapshot($path)
        try {
            if (-not $publisher.PublishChanged('91 0 0 150') -or $publisher.PublishChanged('91 0 0 150')) {
                throw 'A changed snapshot must publish once even with an older reader'
            }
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
    $first = @(10,20,250,170,16,0,0,150)
    $second = @(10,20,250,170,91,0,0,150)
    $third = @(10,20,272,170,166,0,0,150)
    Assert-SemanticHalfPage $first $second 1
    Assert-SemanticHalfPage $second $third 1
    Assert-SemanticHalfPage $third $second -1
    foreach ($bad in @(
        @{ sample = $first; direction = 1 },
        @{ sample = $second; direction = -1 },
        @{ sample = @(10,20,250,170,91,1,0,150); direction = 1 },
        @{ sample = @(10,20,250,170,90,0,0,160); direction = 1 },
        @{ sample = @(10,20,250,170,89,0,0,150); direction = 1 }
    )) {
        $rejected = $false
        try { Assert-SemanticHalfPage $first $bad.sample $bad.direction }
        catch { if ($_.Exception.Message -notlike 'Explicit half-page mismatch:*') { throw }; $rejected = $true }
        if (-not $rejected) { throw 'Invalid half-page measurement was accepted' }
    }
    Write-Output 'WPF snapshot and consecutive half-page receipt checks passed'
}
