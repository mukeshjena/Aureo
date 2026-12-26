# C# and .NET
`aureo add dotnet` brings the .NET 10 SDK. In a project that exists, read the .csproj, Program.cs and two neighbouring files, and keep its versions and habits.

## Which kind
- Web app with C# throughout: `dotnet new blazor -n Name -o . --interactivity Auto` (or Server for tools inside a company).
- API: `dotnet new webapi -n Name -o .` with minimal APIs in groups, one file per feature; controllers when the project has them.
- Service: `dotnet new worker`. Tool: `dotnet new console`. Library with tests: `dotnet new sln`, `classlib`, `xunit`.
- Desktop: Avalonia (skill:desktop). MAUI cannot be built on this phone; for a mobile app use skill:android and say why.

## Structure
`src/App` (web), `src/Core` (rules, no framework), `src/Data` (EF Core), `tests/`. Small programs stay one project. Nullable on, warnings as errors, file-scoped namespaces, records for data, `async` to the top with a `CancellationToken`, `ILogger` with templates, options bound to classes and validated at the start.
- EF Core with SQLite to begin with (`Microsoft.EntityFrameworkCore.Sqlite`), PostgreSQL when it goes online. Migrations are kept in the project. `AsNoTracking` for reading, projections with `Select` instead of whole entities, paging on every list.
- Errors as ProblemDetails, checks at the edge (`AddValidation` or FluentValidation), `TypedResults`, OpenAPI from the framework. Secrets in `dotnet user-secrets` or the environment, never in appsettings.json.
- Sign-in: ASP.NET Core Identity, not something of your own.

## Look
The sample's Bootstrap look goes out completely. Own CSS with tokens in `wwwroot/app.css` and `.razor.css` beside each component; skill:web-design has the craft. `@key` in lists, `Virtualize` for long ones, `EditForm` with validation, streaming rendering for slow pages, loading and error states everywhere.

## Check
`dotnet build -warnaserror`, `dotnet test`, then `dotnet run --urls http://localhost:5080` with background="yes" and look at it. `dotnet format` at the end. Hand over with one command to start it, and `dotnet publish -c Release` for a server.
Usual faults: a captured DbContext in a singleton, `.Result` that blocks, `DateTime.Now` instead of `DateTimeOffset.UtcNow`, money as double instead of decimal.
