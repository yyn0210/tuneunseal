# Read the PE Optional Header Subsystem field without external tools.
# Subsystem 2 = Windows GUI, 3 = Windows console.
function Read-PeSubsystem {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory = $true)]
        [string]$Path
    )

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "PE 头校验失败：文件不存在：$Path"
    }
    $stream = [System.IO.File]::OpenRead($Path)
    try {
        if ($stream.Length -lt 0x40) {
            throw "PE 头校验失败：文件过短：$Path"
        }
        $reader = New-Object System.IO.BinaryReader($stream)
        $stream.Position = 0
        if ($reader.ReadUInt16() -ne 0x5A4D) {
            throw "PE 头校验失败：缺少 MZ 签名：$Path"
        }
        $stream.Position = 0x3C
        $peOffset = $reader.ReadInt32()
        if ($peOffset -lt 0 -or $peOffset + 24 + 70 -gt $stream.Length) {
            throw "PE 头校验失败：PE 头偏移越界：$Path"
        }
        $stream.Position = $peOffset
        if ($reader.ReadUInt32() -ne 0x00004550) {
            throw "PE 头校验失败：缺少 PE\0\0 签名：$Path"
        }
        $stream.Position = $peOffset + 24
        $magic = $reader.ReadUInt16()
        if ($magic -ne 0x10B -and $magic -ne 0x20B) {
            throw ("PE 头校验失败：未知的可选头魔数 0x{0:X4}：{1}" -f $magic, $Path)
        }
        # Subsystem is at optional-header offset 68 for both PE32 (0x10B) and PE32+ (0x20B).
        $stream.Position = $peOffset + 24 + 68
        return $reader.ReadUInt16()
    } finally {
        $stream.Dispose()
    }
}
