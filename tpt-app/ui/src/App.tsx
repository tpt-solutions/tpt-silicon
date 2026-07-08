import Placeholder from "./components/Placeholder";

function App() {
  return (
    <div className="h-screen bg-gray-900 text-white flex flex-col">
      <header className="h-10 bg-gray-800 border-b border-gray-700 flex items-center px-4 shrink-0">
        <span className="font-semibold text-sm">TPT Silicon IDE</span>
      </header>
      <main className="flex-1 flex items-center justify-center">
        <Placeholder />
      </main>
    </div>
  );
}

export default App;
