// Writes v1 test vectors produced by the C# implementation (pwd.core).
//
// Usage: dotnet run --project rs/testdata/generator -- <output folder>
//
// Output:
//   v1-vectors.json  ciphertexts of known plaintexts and names
//   v1-vault/        a vault written by FolderRepository, plus its expected
//                    plaintext listed in v1-vectors.json under "vault"

using System.IO.Abstractions;
using System.Text.Json;
using System.Text.Json.Nodes;
using pwd.core;
using pwd.core.abstractions;

var output = Path.GetFullPath(args.Length > 0 ? args[0] : ".");
Directory.CreateDirectory(output);

var initialisationData = new[]
{
   Enumerable.Range(0, 24).Select(i => (byte)i).ToArray(),
   new byte[24],
};

var passwords = new[] { "pa$$w0rd", "пароль 🔑" };

var contents = new[]
{
   "",
   "a",
   "0123456789abcdef",
   "user: tom\npassword: secret\n",
   "пароль: 密码 🔑\n",
   string.Concat(Enumerable.Repeat("0123456789", 100)),
};

var names = new[] { "website.com", "a", "folder", "ключ", ".hidden", "name with spaces" };

var cases = new JsonArray();
foreach (var data in initialisationData)
foreach (var password in passwords)
{
   var cipher = new AesCipher(password, data);

   var contentCases = new JsonArray();
   foreach (var content in contents)
   {
      contentCases.Add(new JsonObject
      {
         ["plaintext"] = content,
         ["ciphertext"] = Convert.ToBase64String(cipher.Encrypt(content)),
      });
   }

   var nameCases = new JsonArray();
   foreach (var name in names)
   {
      nameCases.Add(new JsonObject
      {
         ["name"] = name,
         ["encoded"] = Base64Url.Instance.Encode(cipher.Encrypt(name)),
      });
   }

   cases.Add(new JsonObject
   {
      ["password"] = password,
      ["initialisationData"] = Convert.ToBase64String(data),
      ["contents"] = contentCases,
      ["names"] = nameCases,
   });
}

// pwd.json exactly as ConfigFile writes it
var fs = new FileSystem();
var configPath = Path.Combine(output, "pwd.json.tmp");
ConfigFile.WriteCipherInitialisationData(fs, configPath, initialisationData[0]);
var configText = File.ReadAllText(configPath);
File.Delete(configPath);

// a vault written by FolderRepository
const string vaultPassword = "pa$$w0rd";
var vaultEntries = new (string Path, string Content)[]
{
   ("/website.com", "user: tom\npassword: secret\n"),
   ("/folder/nested.entry", "password: nested\n"),
   ("/folder/deeper/ключ", "пароль: 密码 🔑\n"),
   ("/.hidden", "hidden: yes\n"),
   ("/empty", ""),
};

var vaultPath = Path.Combine(output, "v1-vault");
if (Directory.Exists(vaultPath))
   Directory.Delete(vaultPath, recursive: true);
Directory.CreateDirectory(vaultPath);

var repository = FolderRepository.Open(vaultPath, vaultPassword);
foreach (var (path, content) in vaultEntries)
   repository.Write(path, content);

var vault = new JsonArray();
foreach (var (path, content) in vaultEntries)
   vault.Add(new JsonObject { ["path"] = path, ["content"] = content });

var document = new JsonObject
{
   ["generator"] = "rs/testdata/generator (C# pwd.core AesCipher, Base64Url, ConfigFile, FolderRepository)",
   ["iterations"] = 600000,
   ["config"] = new JsonObject
   {
      ["initialisationData"] = Convert.ToBase64String(initialisationData[0]),
      ["text"] = configText,
   },
   ["cases"] = cases,
   ["vault"] = new JsonObject
   {
      ["password"] = vaultPassword,
      ["entries"] = vault,
   },
};

File.WriteAllText(
   Path.Combine(output, "v1-vectors.json"),
   document.ToJsonString(new JsonSerializerOptions
   {
      WriteIndented = true,
      Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
   }) + "\n");

Console.WriteLine($"Wrote test vectors to {output}");
